export interface ProjectRecord {
  id: string;
  title: string;
  slug: string;
  description: string | null;
  problem_statement: string | null;
  goals: string | null;
  category: "software" | "tool" | "infrastructure" | "research" | "creative" | string;
  status: "current" | "maintenance" | "future" | "completed" | "archived" | string;
  priority: "low" | "medium" | "high" | "urgent" | string;
  start_date: string | null;
  target_date: string | null;
  completion_date: string | null;
  tech_stack: string | null;
  architecture_notes: string | null;
  documentation_url: string | null;
  is_favorite: boolean;
  progress_percentage: number;
  tags: string[];
  created_at: string;
  updated_at: string;
}

export interface ProjectMilestoneRecord {
  id: string;
  project_id: string;
  title: string;
  description: string | null;
  target_date: string | null;
  status: "pending" | "in_progress" | "completed" | "cancelled" | string;
  sort_order: number;
  completed_at: string | null;
  progress_percentage: number;
  created_at: string;
  updated_at: string;
}

export interface ProjectTaskRecord {
  id: string;
  project_id: string;
  milestone_id: string | null;
  title: string;
  description: string | null;
  status: "todo" | "in_progress" | "done" | "cancelled" | string;
  priority: "low" | "medium" | "high" | string;
  due_date: string | null;
  completed_at: string | null;
  notes: string | null;
  sort_order: number;
  created_at: string;
  updated_at: string;
}

export interface ProjectNoteRecord {
  id: string;
  project_id: string;
  title: string;
  content: string;
  note_type: "general" | "architecture" | "meeting" | "scratchpad" | "decision" | string;
  created_at: string;
  updated_at: string;
}

export interface ProjectLinkRecord {
  id: string;
  project_id: string;
  label: string;
  url: string;
  link_type: "doc" | "repo" | "demo" | "design" | "issue" | "other" | string;
  created_at: string;
}

export interface ProjectDetailRecord {
  project: ProjectRecord;
  milestones: ProjectMilestoneRecord[];
  tasks: ProjectTaskRecord[];
  notes: ProjectNoteRecord[];
  links: ProjectLinkRecord[];
}

export interface CreateProjectInput {
  title: string;
  slug?: string | null;
  description?: string | null;
  problem_statement?: string | null;
  goals?: string | null;
  category?: string | null;
  status?: string | null;
  priority?: string | null;
  start_date?: string | null;
  target_date?: string | null;
  completion_date?: string | null;
  tech_stack?: string | null;
  architecture_notes?: string | null;
  documentation_url?: string | null;
  is_favorite?: boolean | null;
  tags?: string[] | null;
}

export interface UpdateProjectInput {
  id: string;
  title?: string | null;
  slug?: string | null;
  description?: string | null;
  problem_statement?: string | null;
  goals?: string | null;
  category?: string | null;
  status?: string | null;
  priority?: string | null;
  start_date?: string | null;
  target_date?: string | null;
  completion_date?: string | null;
  tech_stack?: string | null;
  architecture_notes?: string | null;
  documentation_url?: string | null;
  is_favorite?: boolean | null;
  tags?: string[] | null;
}

export interface ProjectFilter {
  status?: string | null;
  category?: string | null;
  priority?: string | null;
  is_favorite?: boolean | null;
  search?: string | null;
  tag?: string | null;
}

export interface IdeaRecord {
  id: string;
  title: string;
  raw_input: string;
  summary: string | null;
  problem_statement: string | null;
  target_audience: string | null;
  status: "captured" | "refining" | "analyzed" | "converted" | "archived" | "discarded" | string;
  converted_project_id: string | null;
  is_favorite: boolean;
  created_at: string;
  updated_at: string;
}

export interface CreateIdeaInput {
  title?: string | null;
  raw_input: string;
  summary?: string | null;
  problem_statement?: string | null;
  target_audience?: string | null;
}

export interface UpdateIdeaInput {
  id: string;
  title?: string | null;
  summary?: string | null;
  problem_statement?: string | null;
  target_audience?: string | null;
  status?: string | null;
  is_favorite?: boolean | null;
}

export interface IdeaAnalysisRecord {
  id: string;
  idea_id: string;
  recommendation: "standalone" | "feature" | "extend" | "merge" | "reuse" | "save_for_later" | "need_info" | string;
  primary_matched_project_id: string | null;
  confidence: number;
  reasoning: string;
  matched_features: string | null; // JSON array of string
  deterministic_score: number;
  semantic_score: number | null;
  provider_used: string;
  status: "pending" | "accepted" | "overridden" | "dismissed" | string;
  created_at: string;
}

export interface ProjectComparisonResult {
  project_a_id: string;
  project_a_title: string;
  project_b_id: string;
  project_b_title: string;
  similarity_score: number;
  shared_technologies: string[];
  shared_capabilities: string[];
  overlapping_keywords: string[];
  recommendation: "merge" | "modularize" | "shared_library" | "independent" | string;
  reasoning: string;
}
