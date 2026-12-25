export type AnyObj = Record<string, any>;

export interface Subject {
  id: string;
  name: string;
  exam: string;
  color: string;
}

export interface Point {
  id: string;
  title: string;
  body: string;
}

export interface Formula {
  id: string;
  name: string;
  body: string;
}

export interface Chapter {
  id: string;
  subject: string;
  name: string;
  points: Point[];
  formulas: Formula[];
}

export interface Question {
  id: string;
  ch: string;
  type: "choice" | "tf" | "blank" | "short" | string;
  stem: string;
  opts?: string[];
  ans?: number | boolean | string | null;
  ansText?: string;
  exp?: string;
  subjectId?: string;
  chapterId?: string;
  source?: string;
  images?: AnyObj[];
  [key: string]: any;
}

export interface Bank {
  subjects: Subject[];
  chapters: Chapter[];
  questions: Question[];
}

export interface StudyState {
  masteredPoints: string[];
  rememberedCards: string[];
  cards: Record<string, number>;
  answered: Record<string, AnyObj>;
  wrong: Record<string, AnyObj>;
  examOverrides: Record<string, string>;
  examDates?: Record<string, string>;
  settings?: AnyObj;
  [key: string]: any;
}

export interface Overview {
  generatedAt?: string;
  examDates?: Record<string, string>;
  activeSubjects?: string[];
  subjects: AnyObj[];
  totals: AnyObj;
  wrong?: AnyObj;
  [key: string]: any;
}

export interface StudySnapshot {
  bank: Bank;
  state: StudyState;
  overview: Overview;
  settings: AnyObj;
  loadInfo?: AnyObj;
  generatedAt?: string;
}

export interface ShuyuanTemplateItem {
  knowledgeId: number | string;
  knowledgeName?: string;
  titleTypeId: number | string;
  titleTypeName?: string;
  levelId: number | string;
  levelName?: string;
  questionNum: number;
  score: number;
}

export interface ShuyuanTemplate {
  id: string;
  name: string;
  note?: string;
  courseId: number | string;
  courseName?: string;
  items: ShuyuanTemplateItem[];
  createdAt?: string;
  updatedAt?: string;
  lastUsedAt?: string | null;
}

export interface ShuyuanPaper {
  logId: string;
  courseId?: number | string;
  templateId?: string;
  templateName?: string;
  createdAt?: string;
  status?: string;
  demo?: boolean;
  demoNote?: string;
  questionCount?: number;
  totalScore?: number;
  answers?: Record<string, string>;
  questions?: AnyObj[];
  images?: Record<string, AnyObj[]>;
  result?: any;
  submitMessage?: string;
  [key: string]: any;
}

export interface SyncConfig {
  url: string;
  username: string;
  password?: string;
  remote_path: string;
  auto_sync: boolean;
  has_password?: boolean;
}

export interface SyncBundle {
  config: SyncConfig;
  status: AnyObj;
  error?: string;
}

export interface AppInfo {
  version: string;
  platform: string;
  dataDir: string;
  [key: string]: any;
}

export interface QuizSession {
  mode: "quiz";
  subjectId: string;
  label: string;
  ids: string[];
  index: number;
  input: string;
  submitted: boolean;
  submitting: boolean;
  result: AnyObj | null;
  selfStage: boolean;
  correct: number;
  wrong: number;
  finished: boolean;
  phase: "quiz" | "summary";
}

export interface WrongData {
  items: AnyObj[];
  count: number;
  activeCount: number;
  dueCount: number;
  loading: boolean;
  error: string;
  key: string;
}
