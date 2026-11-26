import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, waitFor, fireEvent } from '@testing-library/react';
import '@testing-library/jest-dom/vitest';
import { AiPage } from '../pages/AiPage';
import type { PlatformAiStatus, PrivacyAnalysis, RoutedInferenceResult, AiProposalAction, ConfirmedActionResult } from '../types/ai';

vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn(),
}));

import { invoke } from '@tauri-apps/api/core';

const mockStatus: PlatformAiStatus = {
  ollama_available: true,
  ollama_model: 'qwen3.5:0.8b',
  ollama_memory_mb: 16384,
  ollama_memory_sufficient: true,
  cloud_provider_name: 'gemini-flash',
  cloud_quota_today: 10,
  cloud_quota_limit: 1500,
  cloud_quota_remaining: 1490,
  cloud_cost_inr: 0.0,
  providers: [
    {
      provider_name: 'local_ollama',
      available: true,
      is_local: true,
      detail: 'Active (qwen3.5:0.8b)',
    },
    {
      provider_name: 'gemini-flash',
      available: true,
      is_local: false,
      detail: 'Active (₹0.00 spent, 1490/1500 daily requests remaining)',
    },
    {
      provider_name: 'deterministic_heuristic',
      available: true,
      is_local: true,
      detail: 'Always available offline fallback',
    },
  ],
};

describe('Phase 8 Stage 8.1 - AiPage Frontend Tests', () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  it('renders platform status cards and verifies ₹0 cost invariant', async () => {
    vi.mocked(invoke).mockImplementation(async (cmd: string) => {
      if (cmd === 'get_ai_platform_status_cmd') return mockStatus;
      return null;
    });

    render(<AiPage isTauriEnv={true} />);

    expect(screen.getByText('AI Assistant Workspace')).toBeInTheDocument();

    await waitFor(() => {
      expect(screen.getByText('qwen3.5:0.8b')).toBeInTheDocument();
      expect(screen.getByText('1490 / 1500 calls left')).toBeInTheDocument();
      expect(screen.getByText('Zero Secret Exfiltration')).toBeInTheDocument();
      expect(screen.getByText('Strict ₹0 / Month')).toBeInTheDocument();
    });
  });

  it('toggles cloud consent policy checkbox', async () => {
    vi.mocked(invoke).mockImplementation(async (cmd: string) => {
      if (cmd === 'get_ai_platform_status_cmd') return mockStatus;
      return null;
    });

    render(<AiPage isTauriEnv={true} />);

    const consentCheckbox = screen.getByLabelText('Allow Cloud for Private Data') as HTMLInputElement;
    expect(consentCheckbox.checked).toBe(false);

    fireEvent.click(consentCheckbox);
    expect(consentCheckbox.checked).toBe(true);
  });

  it('previews live sensitivity warning when typing secrets or code', async () => {
    vi.mocked(invoke).mockImplementation(async (cmd: string, args?: any) => {
      if (cmd === 'get_ai_platform_status_cmd') return mockStatus;
      if (cmd === 'classify_text_sensitivity_cmd') {
        const text: string = args?.text || '';
        if (text.includes('sk-')) {
          const secretAnalysis: PrivacyAnalysis = {
            level: 'secret',
            reasons: ['Detected API credential'],
            cloud_eligible_with_consent: false,
            cloud_eligible_without_consent: false,
          };
          return secretAnalysis;
        }
        const pubAnalysis: PrivacyAnalysis = {
          level: 'public',
          reasons: [],
          cloud_eligible_with_consent: true,
          cloud_eligible_without_consent: true,
        };
        return pubAnalysis;
      }
      return null;
    });

    render(<AiPage isTauriEnv={true} />);

    const input = screen.getByPlaceholderText(/Ask a question or enter/i);
    fireEvent.change(input, { target: { value: 'sk-ant-testkey12345678' } });

    await waitFor(() => {
      expect(screen.getByText(/Secrets detected! Cloud transmission will be strictly blocked./i)).toBeInTheDocument();
    });
  });

  it('submits a structured proposal command and confirms human-in-the-loop action', async () => {
    const mockProposal: AiProposalAction = {
      id: 'prop-101',
      action_type: 'create_idea',
      title: 'Record Idea: Distributed SQLite Backup',
      summary: 'Proposed new idea from prompt',
      payload: {
        title: 'Distributed SQLite Backup',
        raw_input: 'Distributed SQLite Backup',
        tags: ['ai-captured'],
      },
      status: 'pending',
      provenance: 'deterministic_intent_parser',
      model_used: 'intent-engine-v1',
      created_at: new Date().toISOString(),
    };

    const mockAppliedResult: ConfirmedActionResult = {
      proposal_id: 'prop-101',
      entity_type: 'idea',
      entity_id: 'idea-xyz-999',
      status: 'applied',
      message: "Successfully created idea 'Distributed SQLite Backup'",
    };

    vi.mocked(invoke).mockImplementation(async (cmd: string) => {
      if (cmd === 'get_ai_platform_status_cmd') return mockStatus;
      if (cmd === 'generate_ai_action_proposal_cmd') return mockProposal;
      if (cmd === 'confirm_ai_action_proposal_cmd') return mockAppliedResult;
      return null;
    });

    render(<AiPage isTauriEnv={true} />);

    const input = screen.getByPlaceholderText(/Ask a question or enter/i);
    fireEvent.change(input, { target: { value: 'Create idea: Distributed SQLite Backup' } });

    const sendBtn = screen.getByRole('button', { name: /Send/i });
    fireEvent.click(sendBtn);

    // Verify proposal card rendered in pending state
    await waitFor(() => {
      expect(screen.getByText('Record Idea: Distributed SQLite Backup')).toBeInTheDocument();
      expect(screen.getByText('PENDING')).toBeInTheDocument();
      expect(screen.getByRole('button', { name: /Confirm & Apply/i })).toBeInTheDocument();
    });

    // Click Confirm & Apply
    const confirmBtn = screen.getByRole('button', { name: /Confirm & Apply/i });
    fireEvent.click(confirmBtn);

    // Verify confirmation message displayed
    await waitFor(() => {
      expect(screen.getByText("Successfully created idea 'Distributed SQLite Backup'")).toBeInTheDocument();
      expect(screen.getByText('APPLIED')).toBeInTheDocument();
    });
  });

  it('submits a general question and displays routed response with provenance', async () => {
    const mockRouted: RoutedInferenceResult = {
      response: 'SQLite WAL mode allows concurrent readers while a writer writes to the WAL file.',
      provider_used: 'local_ollama',
      provenance: 'local_model',
      model_used: 'qwen3.5:0.8b',
      privacy_analysis: {
        level: 'public',
        reasons: [],
        cloud_eligible_with_consent: true,
        cloud_eligible_without_consent: true,
      },
      routing_rationale: 'Local Ollama execution',
      duration_ms: 150,
      cost_inr: 0.0,
    };

    vi.mocked(invoke).mockImplementation(async (cmd: string) => {
      if (cmd === 'get_ai_platform_status_cmd') return mockStatus;
      if (cmd === 'execute_routed_prompt_cmd') return mockRouted;
      return null;
    });

    render(<AiPage isTauriEnv={true} />);

    const input = screen.getByPlaceholderText(/Ask a question or enter/i);
    fireEvent.change(input, { target: { value: 'Explain SQLite WAL mode' } });

    const sendBtn = screen.getByRole('button', { name: /Send/i });
    fireEvent.click(sendBtn);

    await waitFor(() => {
      expect(screen.getByText(/SQLite WAL mode allows concurrent readers/i)).toBeInTheDocument();
      expect(screen.getByText('local_ollama')).toBeInTheDocument();
    });
  });
});
