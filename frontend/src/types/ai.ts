export type SensitivityLevel = 'public' | 'private' | 'secret';

export interface PrivacyAnalysis {
  level: SensitivityLevel;
  reasons: string[];
  cloud_eligible_with_consent: boolean;
  cloud_eligible_without_consent: boolean;
}

export interface ProviderHealth {
  provider_name: string;
  available: boolean;
  is_local: boolean;
  detail: string;
}

export interface PlatformAiStatus {
  ollama_available: boolean;
  ollama_model: string;
  ollama_memory_mb: number;
  ollama_memory_sufficient: boolean;
  cloud_provider_name: string;
  cloud_quota_today: number;
  cloud_quota_limit: number;
  cloud_quota_remaining: number;
  cloud_cost_inr: number;
  providers: ProviderHealth[];
}

export interface RoutedInferenceResult {
  response: string;
  provider_used: string;
  provenance: string;
  model_used: string;
  privacy_analysis: PrivacyAnalysis;
  routing_rationale: string;
  duration_ms: number;
  cost_inr: number;
}

export interface AiProposalAction {
  id: string;
  action_type: 'create_idea' | 'create_project' | 'create_task' | 'information_query';
  title: string;
  summary: string;
  payload: Record<string, any>;
  status: 'pending' | 'approved' | 'rejected' | 'applied';
  provenance: string;
  model_used: string;
  created_at: string;
}

export interface ConfirmedActionResult {
  proposal_id: string;
  entity_type: string;
  entity_id: string;
  status: string;
  message: string;
}
