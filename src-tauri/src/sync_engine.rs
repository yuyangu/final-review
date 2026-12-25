//! WebDAV 语义合并：JSON 文件 + 集合/记录 3-way 合并 + 冲突副本。
use crate::storage::{atomic_write_bytes, atomic_write_json, now_iso, now_ms};
use crate::study::StudyState;
use crate::sync::{self, SyncConfig};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

const BASE_FILE: &str = "sync_base.json";

fn sha256_hex(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    hex::encode(h.finalize())
}

fn as_map(v: &Value) -> Map<String, Value> {
    v.as_object().cloned().unwrap_or_default()
}

fn as_string_set(v: Option<&Value>) -> BTreeSet<String> {
    v.and_then(|x| x.as_array())
        .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
        .unwrap_or_default()
}

fn ts_of(v: Option<&Value>) -> String {
    let Some(v) = v else { return String::new() };
    for key in ["updatedAt", "updated_at", "submittedAt", "lastUsedAt", "lastWrongAt", "createdAt"] {
        if let Some(s) = v.get(key).and_then(|x| x.as_str()) {
            if !s.is_empty() { return s.to_string(); }
        }
        if let Some(n) = v.get(key).and_then(|x| x.as_u64()) {
            if n > 0 { return format!("{:020}", n); }
        }
    }
    String::new()
}

fn merge_string_set(
    local: Option<&Value>,
    remote: Option<&Value>,
    base: Option<&Value>,
) -> Value {
    let l = as_string_set(local);
    let r = as_string_set(remote);
    let b = as_string_set(base);
    let mut out = BTreeSet::new();
    let keys: BTreeSet<String> = l.iter().chain(r.iter()).chain(b.iter()).cloned().collect();
    for k in keys {
        let (li, ri, bi) = (l.contains(&k), r.contains(&k), b.contains(&k));
        let keep = if bi { li && ri } else { li || ri };
        // 在 base 中存在的项：任一端删除即删除；两端都保留则保留；两端都删除也删除
        if keep { out.insert(k); }
    }
    json!(out.into_iter().collect::<Vec<_>>())
}

fn merge_scalar_map(
    local: &Map<String, Value>,
    remote: &Map<String, Value>,
    base: &Map<String, Value>,
    conflicts: &mut Vec<Value>,
    kind: &str,
) -> Map<String, Value> {
    let mut out = Map::new();
    let keys: BTreeSet<String> = local.keys().chain(remote.keys()).chain(base.keys()).cloned().collect();
    for k in keys {
        let l = local.get(&k);
        let r = remote.get(&k);
        let b = base.get(&k);
        let val = if l == r {
            l.cloned()
        } else if l == b {
            r.cloned()
        } else if r == b {
            l.cloned()
        } else {
            conflicts.push(json!({"kind":kind,"key":k,"kept":"local"}));
            l.cloned()
        };
        if let Some(v) = val { out.insert(k, v); }
    }
    out
}

fn merge_record_map(
    local: &Map<String, Value>,
    remote: &Map<String, Value>,
    base: &Map<String, Value>,
) -> Map<String, Value> {
    let mut out = Map::new();
    let keys: BTreeSet<String> = local.keys().chain(remote.keys()).chain(base.keys()).cloned().collect();
    for k in keys {
        let l = local.get(&k);
        let r = remote.get(&k);
        let b = base.get(&k);
        let val = match (l, r) {
            (Some(a), Some(c)) => {
                if a == c { Some(a.clone()) }
                else if b == Some(a) { Some(c.clone()) }
                else if b == Some(c) { Some(a.clone()) }
                else {
                    let ta = ts_of(Some(a));
                    let tc = ts_of(Some(c));
                    if tc > ta { Some(c.clone()) } else { Some(a.clone()) }
                }
            }
            (Some(a), None) => {
                if b == Some(a) { None } else { Some(a.clone()) }
            }
            (None, Some(c)) => {
                if b == Some(c) { None } else { Some(c.clone()) }
            }
            _ => None,
        };
        if let Some(v) = val { out.insert(k, v); }
    }
    out
}

fn merge_study(local: &Value, remote: &Value, base: &Value, conflicts: &mut Vec<Value>) -> Value {
    let l = as_map(local);
    let r = as_map(remote);
    let b = as_map(base);
    let mut out = l.clone();
    // masteredPoints：集合 3-way（任一端删除即删除，新增取并集）
    out.insert("masteredPoints".into(), merge_string_set(l.get("masteredPoints"), r.get("masteredPoints"), b.get("masteredPoints")));
    // cards：按更新时间不可得，3-way + 最大计数
    let lc = as_map(l.get("cards").unwrap_or(&Value::Null));
    let rc = as_map(r.get("cards").unwrap_or(&Value::Null));
    let bc = as_map(b.get("cards").unwrap_or(&Value::Null));
    let mut cards = Map::new();
    let ckeys: BTreeSet<String> = lc.keys().chain(rc.keys()).chain(bc.keys()).cloned().collect();
    for k in ckeys {
        let lv = lc.get(&k).and_then(|x| x.as_i64()).unwrap_or(0);
        let rv = rc.get(&k).and_then(|x| x.as_i64()).unwrap_or(0);
        let bv = bc.get(&k).and_then(|x| x.as_i64()).unwrap_or(0);
        let v = if lv == rv { lv } else if lv == bv { rv } else if rv == bv { lv } else { lv.max(rv) };
        if v != 0 { cards.insert(k, json!(v)); }
    }
    out.insert("cards".into(), Value::Object(cards));
    // answered / wrong：逐条按 updatedAt 较新者
    for key in ["answered", "wrong"] {
        let lm = as_map(l.get(key).unwrap_or(&Value::Null));
        let rm = as_map(r.get(key).unwrap_or(&Value::Null));
        let bm = as_map(b.get(key).unwrap_or(&Value::Null));
        let merged = merge_record_map(&lm, &rm, &bm);
        out.insert(key.into(), Value::Object(merged));
    }
    // examDates / examOverrides / settings：逐键 3-way
    let l_ed = as_map(l.get("examDates").or_else(|| l.get("exam_dates")).unwrap_or(&Value::Null));
    let r_ed = as_map(r.get("examDates").or_else(|| r.get("exam_dates")).unwrap_or(&Value::Null));
    let b_ed = as_map(b.get("examDates").or_else(|| b.get("exam_dates")).unwrap_or(&Value::Null));
    let merged_dates = merge_scalar_map(&l_ed, &r_ed, &b_ed, conflicts, "examDate");
    let dates_val = Value::Object(merged_dates.clone());
    out.insert("examDates".into(), dates_val.clone());
    out.insert("exam_dates".into(), dates_val);
    out.insert("examOverrides".into(), Value::Object(merged_dates));
    let ls = as_map(l.get("settings").unwrap_or(&Value::Null));
    let rs = as_map(r.get("settings").unwrap_or(&Value::Null));
    let bs = as_map(b.get("settings").unwrap_or(&Value::Null));
    out.insert("settings".into(), Value::Object(merge_scalar_map(&ls, &rs, &bs, conflicts, "setting")));
    // schemaVersion 取最大
    let sv = l.get("schemaVersion").or_else(|| l.get("schema_version")).and_then(|x| x.as_u64()).unwrap_or(2)
        .max(r.get("schemaVersion").or_else(|| r.get("schema_version")).and_then(|x| x.as_u64()).unwrap_or(2));
    out.insert("schemaVersion".into(), json!(sv));
    out.remove("rememberedCards");
    out.remove("remembered_cards");
    out.insert("updatedAt".into(), json!(now_ms()));
    Value::Object(out)
}

fn template_list(v: &Value) -> Vec<Value> {
    v.get("templates").and_then(|x| x.as_array()).cloned().unwrap_or_default()
}

fn template_map(v: &Value) -> BTreeMap<String, Value> {
    let mut m = BTreeMap::new();
    for item in template_list(v) {
        if let Some(id) = item.get("id").and_then(|x| x.as_str()) {
            m.insert(id.to_string(), item);
        }
    }
    m
}

fn merge_templates(local: Option<&Value>, remote: Option<&Value>, base: Option<&Value>, conflicts: &mut Vec<Value>) -> Option<Value> {
    let (Some(local), Some(remote)) = (local, remote) else {
        if local.is_some() { return local.cloned(); }
        if remote.is_some() { return remote.cloned(); }
        return base.cloned();
    };
    let lm = template_map(local);
    let rm = template_map(remote);
    let bm = base.map(template_map).unwrap_or_default();
    let keys: BTreeSet<String> = lm.keys().chain(rm.keys()).chain(bm.keys()).cloned().collect();
    let mut out_list: Vec<Value> = Vec::new();
    let now_s = now_iso();
    for id in keys {
        let l = lm.get(&id);
        let r = rm.get(&id);
        let b = bm.get(&id);
        let chosen: Option<Value> = match (l, r) {
            (Some(a), Some(c)) => {
                if a == c { Some(a.clone()) }
                else if b == Some(a) { Some(c.clone()) }
                else if b == Some(c) { Some(a.clone()) }
                else {
                    let ta = ts_of(Some(a));
                    let tc = ts_of(Some(c));
                    let (win, lose) = if tc > ta { (c, a) } else { (a, c) };
                    let mut copy = lose.clone();
                    if let Some(o) = copy.as_object_mut() {
                        let cid = format!("{}-conflict-{}", id, &uuid::Uuid::new_v4().simple().to_string()[..6]);
                        o.insert("id".into(), json!(cid));
                        let old_name = o.get("name").and_then(|x| x.as_str()).unwrap_or("模板").to_string();
                        o.insert("name".into(), json!(format!("{old_name}（冲突副本）")));
                        o.insert("createdAt".into(), json!(now_s));
                        o.insert("updatedAt".into(), json!(now_s));
                        conflicts.push(json!({"kind":"template","id":id,"conflictId":cid,"kept": if tc > ta {"remote"} else {"local"}}));
                        out_list.push(copy);
                    }
                    Some(win.clone())
                }
            }
            (Some(a), None) => {
                if b.is_some() && b == Some(a) { None } else { Some(a.clone()) }
            }
            (None, Some(c)) => {
                if b.is_some() && b == Some(c) { None } else {
                    if b.is_some() {
                        conflicts.push(json!({"kind":"template","id":id,"kept":"remote","note":"一端删除、另一端保留或修改"}));
                    }
                    Some(c.clone())
                }
            }
            (None, None) => None,
        };
        if let Some(v) = chosen { out_list.push(v); }
    }
    let mut out = local.clone();
    if let Some(o) = out.as_object_mut() {
        o.insert("templates".into(), json!(out_list));
        o.insert("updatedAt".into(), json!(now_s));
    }
    Some(out)
}

fn is_final_paper(p: &Value) -> bool {
    if p.get("result").map(|x| !x.is_null() && x.as_object().map(|o| !o.is_empty()).unwrap_or(true)).unwrap_or(false) {
        return true;
    }
    matches!(p.get("status").and_then(|x| x.as_str()), Some("submitted") | Some("done") | Some("completed") | Some("finished"))
}

fn paper_map_from_dir(papers_dir: &Path) -> BTreeMap<String, Value> {
    let mut out = BTreeMap::new();
    if let Ok(rd) = fs::read_dir(papers_dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_file() && p.extension().and_then(|s| s.to_str()) == Some("json") {
                if let Ok(text) = fs::read_to_string(&p) {
                    if let Ok(v) = serde_json::from_str::<Value>(&text) {
                        let id = v.get("logId").and_then(|x| x.as_str()).map(String::from)
                            .or_else(|| p.file_stem().and_then(|s| s.to_str()).map(String::from))
                            .unwrap_or_default();
                        if !id.is_empty() { out.insert(id, v); }
                    }
                }
            }
        }
    }
    out
}

fn make_paper_conflict(orig_id: &str, loser: &Value) -> (String, Value) {
    let suffix = &uuid::Uuid::new_v4().simple().to_string()[..6];
    let new_id = format!("{orig_id}-conflict-{suffix}");
    let mut copy = loser.clone();
    let now_s = now_iso();
    if let Some(o) = copy.as_object_mut() {
        o.insert("logId".into(), json!(new_id));
        let name = o.get("templateName").and_then(|x| x.as_str()).unwrap_or("试卷").to_string();
        o.insert("templateName".into(), json!(format!("{name}（冲突副本）")));
        o.insert("updatedAt".into(), json!(now_s));
        o.insert("createdAt".into(), json!(now_s));
        o.insert("_conflictOf".into(), json!(orig_id));
    }
    (new_id, copy)
}

fn merge_papers(
    local: &BTreeMap<String, Value>,
    remote: &BTreeMap<String, Value>,
    base: &BTreeMap<String, Value>,
    conflicts: &mut Vec<Value>,
) -> BTreeMap<String, Value> {
    let keys: BTreeSet<String> = local.keys().chain(remote.keys()).chain(base.keys()).cloned().collect();
    let mut out = BTreeMap::new();
    for id in keys {
        let l = local.get(&id);
        let r = remote.get(&id);
        let b = base.get(&id);
        match (l, r) {
            (Some(a), Some(c)) => {
                if a == c { out.insert(id, a.clone()); continue; }
                if b == Some(a) { out.insert(id, c.clone()); continue; }
                if b == Some(c) { out.insert(id, a.clone()); continue; }
                if a != c {
                    // 两个版本都相对 base 发生了变化（或 base 缺失，首次两边存在分歧）：不能静默覆盖
                    let lf = is_final_paper(a);
                    let rf = is_final_paper(c);
                    let local_wins = if lf != rf { lf } else { ts_of(Some(a)) >= ts_of(Some(c)) };
                    let (win, lose) = if local_wins { (a, c) } else { (c, a) };
                    let (new_id, copy) = make_paper_conflict(&id, lose);
                    // 若冲突副本与赢家回答完全相同（仅元数据差异），不制造噪音
                    let answers_same = win.get("answers") == lose.get("answers");
                    if !answers_same {
                        out.insert(new_id.clone(), copy);
                        conflicts.push(json!({
                            "kind":"paper","logId":id,"conflictId":new_id,
                            "kept": if local_wins {"local"} else {"remote"},
                            "message":format!("试卷 {id} 两边都改过，保留冲突副本 {new_id}")
                        }));
                    }
                    out.insert(id, win.clone());
                }
            }
            (Some(a), None) => {
                if b.is_some() && b == Some(a) { /* 远端删除 */ } else { out.insert(id, a.clone()); }
            }
            (None, Some(c)) => {
                if b.is_some() && b == Some(c) { /* 本端删除 */ } else { out.insert(id, c.clone()); }
            }
            _ => {}
        }
    }
    out
}

fn list_local_images(papers_dir: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut out = BTreeMap::new();
    fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        let Ok(rd) = fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(root, &p, out);
            } else if p.is_file() {
                if let Ok(rel) = p.strip_prefix(root) {
                    let rel_s = rel.to_string_lossy().replace('\\', "/");
                    if rel_s.ends_with(".json") { continue; }
                    if let Ok(bytes) = fs::read(&p) {
                        out.insert(rel_s, bytes);
                    }
                }
            }
        }
    }
    walk(papers_dir, papers_dir, &mut out);
    out
}

fn conflict_name(rel: &str) -> String {
    let suffix = &uuid::Uuid::new_v4().simple().to_string()[..6];
    if let Some(dot) = rel.rfind('.') {
        format!("{}-conflict-{}{}", &rel[..dot], suffix, &rel[dot..])
    } else {
        format!("{rel}-conflict-{suffix}")
    }
}

async fn sync_inner(study: &StudyState, data_dir: &Path) -> Result<(String, Vec<Value>), String> {
    let cfg: SyncConfig = sync::load_config(data_dir);
    if cfg.url.trim().is_empty() {
        return Err("还没有配置 WebDAV 地址".into());
    }
    if cfg.username.trim().is_empty() {
        return Err("还没有填写 WebDAV 用户名".into());
    }
    let password = sync::webdav_password(data_dir)?;
    let client = reqwest::Client::builder()
        .user_agent("FinalReview/2.0")
        .timeout(std::time::Duration::from_secs(90))
        .build()
        .map_err(|e| e.to_string())?;
    sync::ensure_remote_dirs(&client, &cfg, &password).await?;

    let remote_manifest = match sync::dav_get(&client, &cfg, &password, "manifest.json").await? {
        Some(bytes) => serde_json::from_slice::<Value>(&bytes).unwrap_or_else(|_| json!({})),
        None => json!({}),
    };
    let remote_files: Map<String, Value> = as_map(remote_manifest.get("files").unwrap_or(&Value::Null));
    let base_doc = crate::storage::read_json(&data_dir.join(BASE_FILE)).unwrap_or_else(|| json!({}));
    let base_files: Map<String, Value> = as_map(base_doc.get("files").unwrap_or(&Value::Null));
    let base_study = base_doc.get("study").cloned().unwrap_or(Value::Null);
    let base_templates = base_doc.get("templates").cloned();
    let base_papers: BTreeMap<String, Value> = base_doc
        .get("papers").and_then(|x| x.as_object())
        .map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
        .unwrap_or_default();
    let mut conflicts: Vec<Value> = Vec::new();
    let mut uploaded = 0u32;
    let mut downloaded = 0u32;

    // 1) study 合并
    let local_study = study.export_sync()?;
    let mut remote_study = base_study.clone();
    if remote_files.contains_key("study.json") {
        if let Some(bytes) = sync::dav_get(&client, &cfg, &password, "files/study.json").await? {
            if let Ok(v) = serde_json::from_slice::<Value>(&bytes) {
                remote_study = v;
                downloaded += 1;
            }
        }
    }
    let merged_study = merge_study(&local_study, &remote_study, &base_study, &mut conflicts);
    study.apply_sync(merged_study.clone())?;
    let study_bytes = serde_json::to_vec_pretty(&merged_study).map_err(|e| e.to_string())?;
    let new_files_meta = |bytes: &[u8]| json!({"sha256": sha256_hex(bytes), "size": bytes.len()});

    // 2) templates 合并
    let templates_path = data_dir.join("shuyuan").join("templates.json");
    let local_templates = crate::storage::read_json(&templates_path);
    let mut remote_templates: Option<Value> = None;
    if remote_files.contains_key("shuyuan/templates.json") {
        if let Some(bytes) = sync::dav_get(&client, &cfg, &password, "files/shuyuan/templates.json").await? {
            if let Ok(v) = serde_json::from_slice::<Value>(&bytes) {
                remote_templates = Some(v);
                downloaded += 1;
            }
        }
    }
    let merged_templates = merge_templates(local_templates.as_ref(), remote_templates.as_ref(), base_templates.as_ref(), &mut conflicts);
    if let Some(t) = &merged_templates {
        atomic_write_json(&templates_path, t)?;
    }

    // 3) papers 合并
    let papers_dir = data_dir.join("shuyuan").join("papers");
    let local_papers = paper_map_from_dir(&papers_dir);
    let mut remote_papers: BTreeMap<String, Value> = BTreeMap::new();
    for rel in remote_files.keys() {
        if let Some(name) = rel.strip_prefix("shuyuan/papers/") {
            if !name.contains('/') && name.ends_with(".json") {
                if let Some(bytes) = sync::dav_get(&client, &cfg, &password, &format!("files/{rel}")).await? {
                    if let Ok(v) = serde_json::from_slice::<Value>(&bytes) {
                        let id = v.get("logId").and_then(|x| x.as_str()).map(String::from)
                            .unwrap_or_else(|| name.trim_end_matches(".json").to_string());
                        remote_papers.insert(id, v);
                        downloaded += 1;
                    }
                }
            }
        }
    }
    let merged_papers = merge_papers(&local_papers, &remote_papers, &base_papers, &mut conflicts);
    fs::create_dir_all(&papers_dir).map_err(|e| format!("创建试卷目录失败: {e}"))?;
    for (id, p) in &merged_papers {
        let path = papers_dir.join(format!("{id}.json"));
        let old = local_papers.get(id);
        if old != Some(p) {
            atomic_write_json(&path, p)?;
        }
    }

    // 4) 图片等二进制文件
    let mut local_images = list_local_images(&papers_dir);
    let remote_images: Vec<String> = remote_files.keys().filter(|k| k.starts_with("shuyuan/papers/") && !k.ends_with(".json")).cloned().collect();
    let base_images: BTreeSet<String> = base_files.keys().filter(|k| k.starts_with("shuyuan/papers/") && !k.ends_with(".json")).cloned().collect();
    for rel in &remote_images {
        let rmeta = remote_files.get(rel).and_then(|x| x.get("sha256")).and_then(|x| x.as_str()).unwrap_or("").to_string();
        let bmeta = base_files.get(rel).and_then(|x| x.get("sha256")).and_then(|x| x.as_str()).unwrap_or("").to_string();
        let local_rel = rel.strip_prefix("shuyuan/papers/").unwrap_or(rel);
        let local_meta = local_images.get(local_rel).map(|b| sha256_hex(b));
        match local_meta {
            None => {
                if let Some(bytes) = sync::dav_get(&client, &cfg, &password, &format!("files/{rel}")).await? {
                    let path = papers_dir.join(local_rel);
                    atomic_write_bytes(&path, &bytes)?;
                    local_images.insert(local_rel.to_string(), bytes);
                    downloaded += 1;
                }
            }
            Some(lm) => {
                if lm == rmeta { continue; }
                if bmeta == lm {
                    if let Some(bytes) = sync::dav_get(&client, &cfg, &password, &format!("files/{rel}")).await? {
                        let path = papers_dir.join(local_rel);
                        atomic_write_bytes(&path, &bytes)?;
                        local_images.insert(local_rel.to_string(), bytes);
                        downloaded += 1;
                    }
                } else if bmeta == rmeta {
                    // 本端修改过，保留本端
                } else {
                    // 两端都改过：保留本端并另存冲突副本，再取远端
                    if let Some(bytes) = sync::dav_get(&client, &cfg, &password, &format!("files/{rel}")).await? {
                        let conflict_rel = conflict_name(local_rel);
                        let conflict_path = papers_dir.join(&conflict_rel);
                        let local_bytes = local_images.get(local_rel).cloned().unwrap_or_default();
                        atomic_write_bytes(&conflict_path, &local_bytes)?;
                        conflicts.push(json!({"kind":"image","file":rel,"conflictFile":conflict_rel,"kept":"remote"}));
                        let path = papers_dir.join(local_rel);
                        atomic_write_bytes(&path, &bytes)?;
                        local_images.insert(local_rel.to_string(), bytes);
                        downloaded += 1;
                    }
                }
            }
        }
    }
    // 本端已删除的图片：若远端仍等于 base，则从远端删除；否则保留下载回来的远端版本
    for rel in &base_images {
        let local_rel = rel.strip_prefix("shuyuan/papers/").unwrap_or(rel);
        if local_images.contains_key(local_rel) { continue; }
        let rmeta = remote_files.get(rel).and_then(|x| x.get("sha256")).and_then(|x| x.as_str()).unwrap_or("");
        let bmeta = base_files.get(rel).and_then(|x| x.get("sha256")).and_then(|x| x.as_str()).unwrap_or("");
        if rmeta == bmeta {
            let _ = sync::dav_delete(&client, &cfg, &password, &format!("files/{rel}")).await;
        }
    }

    // 5) 上传本地所有同步文件（缺的或内容有变化的）
    let mut manifest_files = Map::new();
    // study
    sync::dav_put(&client, &cfg, &password, "files/study.json", &study_bytes).await?;
    manifest_files.insert("study.json".into(), new_files_meta(&study_bytes));
    uploaded += 1;
    // templates
    if let Some(t) = &merged_templates {
        let bytes = serde_json::to_vec_pretty(t).map_err(|e| e.to_string())?;
        sync::dav_put(&client, &cfg, &password, "files/shuyuan/templates.json", &bytes).await?;
        manifest_files.insert("shuyuan/templates.json".into(), new_files_meta(&bytes));
        uploaded += 1;
    }
    // papers json
    for (id, p) in &merged_papers {
        let bytes = serde_json::to_vec_pretty(p).map_err(|e| e.to_string())?;
        let rel = format!("shuyuan/papers/{id}.json");
        sync::dav_put(&client, &cfg, &password, &format!("files/{rel}"), &bytes).await?;
        manifest_files.insert(rel, new_files_meta(&bytes));
        uploaded += 1;
    }
    // images
    for (local_rel, bytes) in &local_images {
        let rel = format!("shuyuan/papers/{local_rel}");
        let meta = new_files_meta(bytes);
        let remote_same = remote_files.get(&rel).and_then(|x| x.get("sha256")) == meta.get("sha256");
        if !remote_same {
            sync::dav_put(&client, &cfg, &password, &format!("files/{rel}"), bytes).await?;
            uploaded += 1;
        }
        manifest_files.insert(rel, meta);
    }
    let new_manifest = json!({
        "version": 1,
        "updatedAt": now_iso(),
        "appVersion": "2.0.1",
        "files": Value::Object(manifest_files),
    });
    let mb = serde_json::to_vec_pretty(&new_manifest).map_err(|e| e.to_string())?;
    sync::dav_put(&client, &cfg, &password, "manifest.json", &mb).await?;

    // 6) 保存 base 快照
    let papers_base: Map<String, Value> = merged_papers.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
    let base_out = json!({
        "version": 1,
        "syncedAt": now_iso(),
        "files": new_manifest.get("files").cloned().unwrap_or(json!({})),
        "study": merged_study,
        "templates": merged_templates,
        "papers": papers_base,
    });
    atomic_write_json(&data_dir.join(BASE_FILE), &base_out)?;
    let summary = format!("同步完成：上传 {uploaded} 项，处理远端 {downloaded} 项，冲突 {} 项", conflicts.len());
    Ok((summary, conflicts))
}

pub async fn sync_now(study: &StudyState, data_dir: &Path) -> Result<Value, String> {
    match sync_inner(study, data_dir).await {
        Ok((summary, conflicts)) => {
            let n = conflicts.len();
            sync::update_status(data_dir, Ok(summary.clone()), conflicts.clone());
            Ok(json!({"ok":true,"summary":summary,"conflicts":conflicts,"conflictCount":n,"status":sync::load_state(data_dir)}))
        }
        Err(e) => {
            sync::update_status(data_dir, Err(e.clone()), Vec::new());
            Err(e)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    use std::thread::JoinHandle;

    struct MockDav {
        url: String,
        files: Arc<Mutex<BTreeMap<String, Vec<u8>>>>,
        stop: Arc<AtomicBool>,
        handle: Option<JoinHandle<()>>,
    }

    impl MockDav {
        fn start() -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let addr = listener.local_addr().unwrap();
            let files: Arc<Mutex<BTreeMap<String, Vec<u8>>>> = Arc::new(Mutex::new(BTreeMap::new()));
            let stop = Arc::new(AtomicBool::new(false));
            let f2 = files.clone();
            let s2 = stop.clone();
            let handle = std::thread::spawn(move || {
                for stream in listener.incoming() {
                    if s2.load(Ordering::SeqCst) { break; }
                    let Ok(mut stream) = stream else { continue };
                    let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(2)));
                    let mut buf = Vec::new();
                    let mut tmp = [0u8; 4096];
                    let header_end = loop {
                        if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") { break Some(pos + 4); }
                        match stream.read(&mut tmp) {
                            Ok(0) => break None,
                            Ok(n) => buf.extend_from_slice(&tmp[..n]),
                            Err(_) => break None,
                        }
                    };
                    let Some(header_end) = header_end else { continue };
                    let head = String::from_utf8_lossy(&buf[..header_end]).to_string();
                    let mut lines = head.split("\r\n");
                    let first = lines.next().unwrap_or("");
                    let mut parts = first.split_whitespace();
                    let method = parts.next().unwrap_or("").to_string();
                    let path = parts.next().unwrap_or("").to_string();
                    let mut content_len = 0usize;
                    for line in lines {
                        if let Some((k, v)) = line.split_once(':') {
                            if k.eq_ignore_ascii_case("content-length") {
                                content_len = v.trim().parse().unwrap_or(0);
                            }
                        }
                    }
                    while buf.len() < header_end + content_len {
                        match stream.read(&mut tmp) { Ok(0) | Err(_) => break, Ok(n) => buf.extend_from_slice(&tmp[..n]) }
                    }
                    let body = if buf.len() >= header_end + content_len { buf[header_end..header_end + content_len].to_vec() } else { Vec::new() };
                    let (status, out): (&str, Vec<u8>) = match method.as_str() {
                        "MKCOL" => ("201 Created", Vec::new()),
                        "PUT" => { f2.lock().unwrap().insert(path.clone(), body); ("201 Created", Vec::new()) }
                        "DELETE" => { f2.lock().unwrap().remove(&path); ("204 No Content", Vec::new()) }
                        "GET" => match f2.lock().unwrap().get(&path).cloned() {
                            Some(b) => ("200 OK", b),
                            None => ("404 Not Found", b"not found".to_vec()),
                        },
                        _ => ("405 Method Not Allowed", Vec::new()),
                    };
                    let resp = format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", out.len());
                    let _ = stream.write_all(resp.as_bytes());
                    let _ = stream.write_all(&out);
                    let _ = stream.flush();
                }
            });
            Self { url: format!("http://{addr}"), files, stop, handle: Some(handle) }
        }
    }

    impl Drop for MockDav {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::SeqCst);
            let _ = std::net::TcpStream::connect(self.url.trim_start_matches("http://"));
            if let Some(h) = self.handle.take() { let _ = h.join(); }
        }
    }

    #[test]
    fn study_merge_uses_newer_records_and_set_semantics() {
        let base = json!({
            "masteredPoints": ["p1", "p2"],
            "answered": {"q1": {"right": 1, "wrong": 0, "total": 1, "updatedAt": 10}},
            "wrong": {},
            "cards": {"f1": 1},
            "examDates": {"m": "2026-12-12"},
            "settings": {"x": 1}
        });
        let local = json!({
            "masteredPoints": ["p1", "p3"],
            "answered": {"q1": {"right": 2, "wrong": 1, "total": 3, "updatedAt": 30}},
            "wrong": {"q1": {"qid":"q1","count":1,"streak":0,"updatedAt":30}},
            "cards": {"f1": 3},
            "examDates": {"m": "2026-12-20"},
            "settings": {"x": 2}
        });
        let remote = json!({
            "masteredPoints": ["p1", "p2", "p4"],
            "answered": {"q1": {"right": 1, "wrong": 0, "total": 1, "updatedAt": 20}},
            "wrong": {},
            "cards": {"f1": 2},
            "examDates": {"m": "2026-12-12"},
            "settings": {"x": 1}
        });
        let mut conflicts = Vec::new();
        let m = merge_study(&local, &remote, &base, &mut conflicts);
        let pts = as_string_set(m.get("masteredPoints"));
        assert!(pts.contains("p1") && pts.contains("p3") && pts.contains("p4") && !pts.contains("p2"));
        assert_eq!(m["answered"]["q1"]["right"], 2);
        assert_eq!(m["wrong"]["q1"]["count"], 1);
        assert_eq!(m["cards"]["f1"], 3);
        assert_eq!(m["examDates"]["m"], "2026-12-20");
        assert_eq!(m["settings"]["x"], 2);
        assert!(conflicts.is_empty());
    }

    #[test]
    fn templates_both_changed_keep_conflict_copy() {
        let base = json!({"templates":[{"id":"t1","name":"旧","updatedAt":"2026-01-01T00:00:00Z","items":[]}]});
        let local = json!({"templates":[{"id":"t1","name":"本机","updatedAt":"2026-01-03T00:00:00Z","items":[]}]});
        let remote = json!({"templates":[{"id":"t1","name":"云端","updatedAt":"2026-01-02T00:00:00Z","items":[]}]});
        let mut conflicts = Vec::new();
        let m = merge_templates(Some(&local), Some(&remote), Some(&base), &mut conflicts).unwrap();
        let ts = m["templates"].as_array().unwrap();
        assert_eq!(ts.len(), 2);
        assert!(ts.iter().any(|t| t["name"] == "本机"));
        assert!(ts.iter().any(|t| t["name"].as_str().unwrap().contains("冲突副本")));
        assert_eq!(conflicts.len(), 1);
    }

    #[test]
    fn papers_both_changed_keep_conflict_copy_and_newest_or_final_wins() {
        let base = json!({"40967":{"logId":"40967","status":"draft","answers":{"0":"A"},"updatedAt":"2026-01-01T00:00:00Z"}});
        let local = json!({"40967":{"logId":"40967","status":"draft","answers":{"0":"B","1":"C"},"updatedAt":"2026-01-03T00:00:00Z"}});
        let remote = json!({"40967":{"logId":"40967","status":"draft","answers":{"0":"D"},"updatedAt":"2026-01-02T00:00:00Z"}});
        let lm: BTreeMap<String, Value> = local.as_object().unwrap().iter().map(|(k,v)|(k.clone(),v.clone())).collect();
        let rm: BTreeMap<String, Value> = remote.as_object().unwrap().iter().map(|(k,v)|(k.clone(),v.clone())).collect();
        let bm: BTreeMap<String, Value> = base.as_object().unwrap().iter().map(|(k,v)|(k.clone(),v.clone())).collect();
        let mut conflicts = Vec::new();
        let m = merge_papers(&lm, &rm, &bm, &mut conflicts);
        assert_eq!(m["40967"]["answers"]["0"], "B");
        assert_eq!(m.len(), 2);
        assert_eq!(conflicts.len(), 1);
        let copy = m.values().find(|p| p["logId"] != "40967").unwrap();
        assert_eq!(copy["answers"]["0"], "D");
        assert!(copy["templateName"].as_str().unwrap_or("").contains("冲突副本") || copy["logId"].as_str().unwrap().contains("conflict"));
    }

    #[tokio::test]
    async fn webdav_sync_end_to_end_with_mock_server() {
        let dav = MockDav::start();
        let data_dir = std::env::temp_dir().join(format!("fr-sync-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(data_dir.join("shuyuan/papers")).unwrap();
        let study = StudyState::new(&data_dir).unwrap();
        let mut local_study = study.export_sync().unwrap();
        local_study["masteredPoints"] = json!(["p1"]);
        study.apply_sync(local_study).unwrap();
        std::fs::write(data_dir.join("shuyuan/templates.json"), serde_json::to_string(&json!({
            "version":1,"templates":[{"id":"t-local","name":"本机模板","courseId":1,"items":[],"updatedAt":"2026-01-01T00:00:00Z"}]
        })).unwrap()).unwrap();
        std::fs::write(data_dir.join("shuyuan/papers/40967.json"), serde_json::to_string(&json!({
            "logId":"40967","templateName":"测试卷","status":"draft","answers":{"0":"A"},"updatedAt":"2026-01-02T00:00:00Z"
        })).unwrap()).unwrap();
        let remote_study = json!({
            "schemaVersion":2,"masteredPoints":["p2"],"cards":{},"answered":{},"wrong":{},
            "examDates":{},"examOverrides":{},"settings":{}
        });
        let rb = serde_json::to_vec(&remote_study).unwrap();
        let remote_templates = json!({"version":1,"templates":[{"id":"t-remote","name":"云端模板","courseId":1,"items":[],"updatedAt":"2026-01-01T00:00:00Z"}]});
        let remote_paper = json!({
            "logId":"40967","templateName":"测试卷","status":"draft","answers":{"0":"B"},"updatedAt":"2026-01-03T00:00:00Z"
        });
        {
            let mut files = dav.files.lock().unwrap();
            files.insert("/FinalReview/files/study.json".into(), rb.clone());
            files.insert("/FinalReview/files/shuyuan/templates.json".into(), serde_json::to_vec(&remote_templates).unwrap());
            files.insert("/FinalReview/files/shuyuan/papers/40967.json".into(), serde_json::to_vec(&remote_paper).unwrap());
            files.insert("/FinalReview/manifest.json".into(), serde_json::to_vec(&json!({
                "version":1,
                "files":{
                    "study.json":{"sha256":sha256_hex(&rb),"size":rb.len()},
                    "shuyuan/templates.json":{"sha256":"x","size":1},
                    "shuyuan/papers/40967.json":{"sha256":"x","size":1}
                }
            })).unwrap());
        }
        let cfg = SyncConfig { url: dav.url.clone(), username: "tester".into(), remote_path: "/FinalReview/".into(), auto_sync: false };
        sync::save_config(&data_dir, &cfg).unwrap();
        crate::secrets::secret_save(&data_dir, sync::SYNC_SECRET_KEY, b"pass").unwrap();
        let res = sync_now(&study, &data_dir).await.unwrap();
        assert_eq!(res["ok"], true);
        assert!(res["conflictCount"].as_u64().unwrap() >= 1);
        let merged = study.export_sync().unwrap();
        let pts = as_string_set(merged.get("masteredPoints"));
        assert!(pts.contains("p1") && pts.contains("p2"));
        let tp: Value = serde_json::from_slice(&std::fs::read(data_dir.join("shuyuan/templates.json")).unwrap()).unwrap();
        let names: Vec<String> = tp["templates"].as_array().unwrap().iter().filter_map(|t| t["name"].as_str().map(String::from)).collect();
        assert!(names.contains(&"本机模板".to_string()) && names.contains(&"云端模板".to_string()));
        let paper_files: Vec<_> = std::fs::read_dir(data_dir.join("shuyuan/papers")).unwrap().flatten().filter(|e| e.path().extension().and_then(|s| s.to_str()) == Some("json")).collect();
        assert_eq!(paper_files.len(), 2);
        let files = dav.files.lock().unwrap();
        assert!(files.contains_key("/FinalReview/files/study.json"));
        assert!(files.contains_key("/FinalReview/files/shuyuan/templates.json"));
        assert!(files.contains_key("/FinalReview/manifest.json"));
        drop(files);
        drop(dav);
        let _ = std::fs::remove_dir_all(&data_dir);
    }
}
