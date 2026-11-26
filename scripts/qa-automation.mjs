import { chromium } from 'playwright';
import path from 'path';
import fs from 'fs';

const BASE_URL = 'http://localhost:1420';
const ARTIFACTS_DIR = path.resolve('artifacts/qa/phase-5-audit');

// Ensure all target subdirectories exist
const subdirs = [
  '01-dashboard',
  '02-projects',
  '03-ideas',
  '04-recommendations',
  '05-comparison',
  '06-project-details',
  '07-settings',
  '08-runtime-errors',
];
for (const dir of subdirs) {
  fs.mkdirSync(path.join(ARTIFACTS_DIR, dir), { recursive: true });
}

// Realistic mock data mirroring our database records
const mockProjects = [
  {
    id: "proj-1",
    title: "Personal Desktop Hub",
    slug: "personal-desktop-hub",
    description: "Local-first dashboard for personal media, knowledge, and project intelligence.",
    problem_statement: "Scattered personal data across disconnected cloud services and local folders.",
    goals: "Unified desktop hub with ₹0 cloud budget, Arch Linux + Wayland optimization, and offline privacy.",
    category: "software",
    status: "current",
    priority: "high",
    start_date: "2026-11-01",
    target_date: "2026-12-01",
    completion_date: null,
    tech_stack: "Rust, Tauri 2, React 19, SQLite, TypeScript, Tailwind CSS 4",
    architecture_notes: "Local-first SQLite with strict read-only repository scanning and offline AI fallback.",
    documentation_url: "https://github.com/r3ge/personal-desktop-hub",
    is_favorite: true,
    progress_percentage: 85,
    tags: ["desktop", "tauri", "rust", "arch-linux"],
    created_at: "2026-11-01T00:00:00Z",
    updated_at: "2026-11-15T22:30:00Z",
  },
  {
    id: "proj-2",
    title: "Crypto Portfolio Tracker",
    slug: "crypto-portfolio-tracker",
    description: "Multi-exchange cryptocurrency tracking and portfolio performance dashboard.",
    problem_statement: "Lack of private, local portfolio tracking across decentralized wallets and CEXs.",
    goals: "Local-first alert engine with deterministic price calculations without paid APIs.",
    category: "software",
    status: "active",
    priority: "medium",
    start_date: "2026-10-15",
    target_date: "2026-12-15",
    completion_date: null,
    tech_stack: "Python, FastAPI, SQLite, WebSockets",
    architecture_notes: "Zero-cloud websocket ingest with local SQLite storage.",
    documentation_url: null,
    is_favorite: false,
    progress_percentage: 45,
    tags: ["crypto", "finance", "python"],
    created_at: "2026-10-15T00:00:00Z",
    updated_at: "2026-11-12T14:20:00Z",
  },
  {
    id: "proj-3",
    title: "Dotfiles & Neovim Config",
    slug: "dotfiles-neovim-config",
    description: "Reproducible Arch Linux Wayland workstation configuration using Hyprland/KDE and Lua.",
    problem_statement: "Manual setup drift between clean installs.",
    goals: "Single-command bootstrap script with secretless public dotfiles repo.",
    category: "devops",
    status: "completed",
    priority: "low",
    start_date: "2026-09-01",
    target_date: "2026-10-01",
    completion_date: "2026-09-28",
    tech_stack: "Lua, Bash, Git, Pacman",
    architecture_notes: "Symlinked via GNU Stow.",
    documentation_url: null,
    is_favorite: true,
    progress_percentage: 100,
    tags: ["arch-linux", "wayland", "neovim", "dotfiles"],
    created_at: "2026-09-01T00:00:00Z",
    updated_at: "2026-09-28T18:00:00Z",
  }
];

const mockIdeas = [
  {
    id: "idea-1",
    title: "Offline RSS Feed Reader Module",
    raw_input: "Add an offline RSS news feed reader directly to Personal Desktop Hub using Rust, SQLite, and feed_rs.",
    summary: "Desktop RSS aggregator integrated into hub sidebar with offline article cache.",
    problem_statement: "Browser tabs for RSS readers consume RAM and leak browsing habits.",
    target_audience: "Desktop power user reading offline technical feeds.",
    status: "analyzed",
    converted_project_id: null,
    is_favorite: true,
    created_at: "2026-11-15T10:00:00Z",
    updated_at: "2026-11-15T11:30:00Z",
  },
  {
    id: "idea-2",
    title: "Telegram Media Auto-Archiver",
    raw_input: "Save Telegram forwarded voice notes and photos to local organized folders.",
    summary: "Durable webhook ingestion engine linking media to personal collections.",
    problem_statement: "Telegram media expires or clutters phone storage.",
    target_audience: "Self-hosted Telegram bot users.",
    status: "draft",
    converted_project_id: null,
    is_favorite: false,
    created_at: "2026-11-15T15:20:00Z",
    updated_at: "2026-11-15T15:20:00Z",
  }
];

const mockRepositories = [
  {
    id: "repo-1",
    name: "dash_comb",
    repo_type: "local",
    local_path: "/home/r3ge/Projects/dash_comb",
    remote_url: "git@github.com:r3ge/personal-desktop-hub.git",
    default_branch: "main",
    current_branch: "main",
    last_commit_hash: "95ad762",
    detected_tech_stack: "Rust, TypeScript, React, Tauri, Vite, SQLite",
    last_scanned_at: "2026-11-15T22:30:00Z",
  }
];

const mockAnalyses = {
  "idea-1": {
    id: "analysis-1",
    idea_id: "idea-1",
    recommendation: "feature",
    primary_matched_project_id: "proj-1",
    confidence: 0.88,
    reasoning: "High architectural synergy with active project 'Personal Desktop Hub'. Both share Rust/Tauri/SQLite desktop foundation.",
    matched_features: JSON.stringify(["Rust", "Tauri", "SQLite", "Desktop Module", "Offline"]),
    deterministic_score: 0.65,
    semantic_score: 0.92,
    provider_used: "ollama (qwen3.5:0.8b)",
    status: "pending",
    created_at: "2026-11-15T11:30:00Z",
  }
};

const mockProjectDetail1 = {
  project: mockProjects[0],
  milestones: [
    {
      id: "ms-1",
      project_id: "proj-1",
      title: "Phase 5 Release: Projects & Ideas Intelligence",
      description: "Local AI inference, repository scanner, overlap analysis, and workspace UI.",
      target_date: "2026-11-20",
      status: "in_progress",
      sort_order: 1,
      completed_at: null,
      progress_percentage: 85,
      created_at: "2026-11-01T00:00:00Z",
      updated_at: "2026-11-15T22:30:00Z",
    },
    {
      id: "ms-2",
      project_id: "proj-1",
      title: "Phase 4 Delivery: Telegram Ingestion & Sync Outbox",
      description: "Durable SQLite webhook capture, rate-limiting, and allowlist validation.",
      target_date: "2026-11-10",
      status: "completed",
      sort_order: 2,
      completed_at: "2026-11-10T18:00:00Z",
      progress_percentage: 100,
      created_at: "2026-10-20T00:00:00Z",
      updated_at: "2026-11-10T18:00:00Z",
    }
  ],
  tasks: [
    {
      id: "task-1",
      project_id: "proj-1",
      milestone_id: "ms-1",
      title: "Visual QA and Playwright Automation Suite",
      description: "Capture real full-screen visual evidence across all 8 workflow modules.",
      status: "in_progress",
      priority: "high",
      due_date: "2026-11-16",
      completed_at: null,
      notes: "Testing localhost connection handling and UI edge cases.",
      sort_order: 1,
      created_at: "2026-11-15T20:00:00Z",
      updated_at: "2026-11-15T22:30:00Z",
    },
    {
      id: "task-2",
      project_id: "proj-1",
      milestone_id: "ms-1",
      title: "Safe Read-Only Repository Scanner",
      description: "Implement local Git scanner avoiding shell execution or private credential leaks.",
      status: "completed",
      priority: "critical",
      due_date: "2026-11-12",
      completed_at: "2026-11-12T16:00:00Z",
      notes: "Audited with 100% passing tests.",
      sort_order: 2,
      created_at: "2026-11-05T00:00:00Z",
      updated_at: "2026-11-12T16:00:00Z",
    }
  ],
  notes: [],
  links: []
};

const mockComparisonResult = {
  project_a_id: "proj-1",
  project_a_title: "Personal Desktop Hub",
  project_b_id: "proj-2",
  project_b_title: "Crypto Portfolio Tracker",
  similarity_score: 0.32,
  shared_technologies: ["SQLite", "TypeScript", "Vite"],
  shared_capabilities: ["Local Storage", "Dashboard UI", "Offline Mode"],
  overlapping_keywords: ["dashboard", "portfolio", "local-first", "sqlite"],
  recommendation: "independent",
  reasoning: "Distinct product domains (personal intelligence hub vs. cryptocurrency market tracker). Maintain as independent projects with shared architectural patterns.",
};

async function setupMockIPC(page) {
  await page.addInitScript((data) => {
    window.__TAURI_INTERNALS__ = {
      invoke: async (cmd, args = {}) => {
        console.log(`[MockIPC] Invoking ${cmd}`, args);

        switch (cmd) {
          case 'get_app_info':
            return {
              name: "Personal Desktop Hub",
              version: "0.5.0",
              target_os: "linux",
              environment: "Arch Linux / KDE Plasma / Wayland",
              timestamp: new Date().toISOString(),
            };
          case 'check_health':
            return {
              status: "healthy",
              db_connected: true,
              session_count: 14,
              message: "Desktop hub backend online, SQLite WAL active.",
            };
          case 'get_database_status':
            return {
              path: "/home/r3ge/.local/data/com.personaldesktophub.app/personal-desktop-hub.db",
              session_count: 14,
              event_count: 128,
              metadata: {
                schema_version: "1.5.0",
                app_name: "Personal Desktop Hub",
                encryption: "local_unencrypted",
                journal_mode: "WAL",
              },
            };
          case 'list_session_events':
            return [
              { id: "evt-1", event_type: "session_start", payload: null, created_at: "2026-11-15T22:00:00Z" },
              { id: "evt-2", event_type: "repo_scanned", payload: JSON.stringify({ repo: "dash_comb" }), created_at: "2026-11-15T22:15:00Z" }
            ];
          case 'list_projects_cmd':
            if (args.filter && args.filter.search) {
              const q = args.filter.search.toLowerCase();
              return data.mockProjects.filter(p => p.title.toLowerCase().includes(q) || p.description.toLowerCase().includes(q));
            }
            if (args.filter && args.filter.status && args.filter.status !== 'all') {
              return data.mockProjects.filter(p => p.status === args.filter.status);
            }
            return data.mockProjects;
          case 'list_ideas_cmd':
            return data.mockIdeas;
          case 'list_repositories_cmd':
            return data.mockRepositories;
          case 'get_latest_idea_analysis_cmd':
            return data.mockAnalyses[args.ideaId] || null;
          case 'get_project_cmd':
            if (args.id === 'proj-1') return data.mockProjectDetail1;
            const p = data.mockProjects.find(item => item.id === args.id);
            return p ? { project: p, milestones: [], tasks: [], notes: [], links: [] } : null;
          case 'compare_projects_cmd':
            return data.mockComparisonResult;
          case 'create_project_cmd':
            const newProj = {
              id: "proj-" + Date.now(),
              title: args.input.title,
              slug: args.input.title.toLowerCase().replace(/\\s+/g, '-'),
              description: args.input.description,
              category: args.input.category || "software",
              status: args.input.status || "draft",
              priority: args.input.priority || "medium",
              start_date: null,
              target_date: null,
              completion_date: null,
              tech_stack: args.input.tech_stack || "",
              architecture_notes: args.input.architecture_notes || null,
              documentation_url: null,
              is_favorite: false,
              progress_percentage: 0,
              tags: args.input.tags || [],
              created_at: new Date().toISOString(),
              updated_at: new Date().toISOString(),
            };
            data.mockProjects.push(newProj);
            return newProj;
          case 'create_idea_cmd':
            const newIdea = {
              id: "idea-" + Date.now(),
              title: args.input.title,
              raw_input: args.input.raw_input,
              summary: args.input.summary || "",
              problem_statement: args.input.problem_statement || "",
              target_audience: args.input.target_audience || "",
              status: "draft",
              converted_project_id: null,
              is_favorite: false,
              created_at: new Date().toISOString(),
              updated_at: new Date().toISOString(),
            };
            data.mockIdeas.push(newIdea);
            return newIdea;
          case 'update_idea_cmd':
            return { ...data.mockIdeas[0], ...args.input };
          case 'analyze_idea_overlap_cmd':
            const analysis = {
              id: "analysis-" + Date.now(),
              idea_id: args.ideaId,
              recommendation: "feature",
              primary_matched_project_id: "proj-1",
              confidence: 0.88,
              reasoning: "High synergy with Personal Desktop Hub codebase.",
              matched_features: JSON.stringify(["Rust", "React", "Tauri"]),
              deterministic_score: 0.65,
              semantic_score: 0.90,
              provider_used: "ollama (qwen3.5:0.8b)",
              status: "pending",
              created_at: new Date().toISOString(),
            };
            data.mockAnalyses[args.ideaId] = analysis;
            return analysis;
          case 'review_idea_analysis_cmd':
            if (data.mockAnalyses[args.ideaId]) {
              data.mockAnalyses[args.ideaId].status = args.decision;
              return data.mockAnalyses[args.ideaId];
            }
            return null;
          case 'toggle_project_task_cmd':
            return { id: args.taskId, status: "completed" };
          case 'create_project_task_cmd':
            return {
              id: "task-" + Date.now(),
              project_id: args.projectId,
              milestone_id: args.milestoneId || null,
              title: args.title,
              status: "todo",
              priority: "medium",
              sort_order: 10,
              created_at: new Date().toISOString(),
              updated_at: new Date().toISOString(),
            };
          case 'list_collections_cmd':
            return [];
          default:
            console.warn(`[MockIPC] Unhandled command: ${cmd}`);
            return null;
        }
      }
    };
  }, { mockProjects, mockIdeas, mockRepositories, mockAnalyses, mockProjectDetail1, mockComparisonResult });
}

async function runQASuite() {
  console.log('🚀 Starting Comprehensive Visual QA & Playwright Automation Suite...');

  const browser = await chromium.launch({ headless: true });
  const context = await browser.newContext({
    viewport: { width: 1440, height: 900 },
    deviceScaleFactor: 2,
  });

  const page = await context.newPage();

  // Listen for console messages and uncaught errors
  const consoleLogs = [];
  const uncaughtErrors = [];
  page.on('console', msg => consoleLogs.push(`[${msg.type()}] ${msg.text()}`));
  page.on('pageerror', err => uncaughtErrors.push(err.message));

  // ----------------------------------------------------
  // SECTION 1: DASHBOARD (01-dashboard/)
  // ----------------------------------------------------
  console.log('📸 Auditing Section 01: Dashboard...');
  await setupMockIPC(page);
  await page.goto(`${BASE_URL}/#/`, { waitUntil: 'networkidle' });
  await page.waitForTimeout(1000);

  await page.screenshot({
    path: path.join(ARTIFACTS_DIR, '01-dashboard', 'dashboard-full.png'),
    fullPage: true,
  });

  await page.screenshot({
    path: path.join(ARTIFACTS_DIR, '01-dashboard', 'dashboard-quick-actions.png'),
    clip: { x: 0, y: 0, width: 1440, height: 600 },
  });

  // ----------------------------------------------------
  // SECTION 2: PROJECTS WORKSPACE (02-projects/)
  // ----------------------------------------------------
  console.log('📸 Auditing Section 02: Projects Workspace...');
  await page.goto(`${BASE_URL}/#/projects`, { waitUntil: 'networkidle' });
  await page.waitForSelector('text=Projects & Ideas Intelligence');
  await page.waitForTimeout(800);

  // Main projects workspace screenshot
  await page.screenshot({
    path: path.join(ARTIFACTS_DIR, '02-projects', 'projects-workspace-main.png'),
    fullPage: true,
  });

  // Test search input filter
  const searchInput = page.locator('input[placeholder*="Search"]').first();
  if (await searchInput.isVisible()) {
    await searchInput.fill('Crypto');
    await page.waitForTimeout(600);
    await page.screenshot({
      path: path.join(ARTIFACTS_DIR, '02-projects', 'projects-search-results.png'),
      fullPage: true,
    });
    await searchInput.clear();
    await page.waitForTimeout(400);
  }

  // Test status filter dropdown
  const statusSelect = page.locator('select').first();
  if (await statusSelect.isVisible()) {
    await statusSelect.selectOption('current');
    await page.waitForTimeout(500);
    await page.screenshot({
      path: path.join(ARTIFACTS_DIR, '02-projects', 'projects-filter-active.png'),
      fullPage: true,
    });
    await statusSelect.selectOption('all');
    await page.waitForTimeout(400);
  }

  // Open "New Project" modal
  const newProjectBtn = page.locator('button:has-text("New Project")').first();
  if (await newProjectBtn.isVisible()) {
    await newProjectBtn.click();
    await page.waitForTimeout(600);
    await page.screenshot({
      path: path.join(ARTIFACTS_DIR, '02-projects', 'projects-new-project-modal.png'),
    });
    await page.keyboard.press('Escape');
    await page.waitForTimeout(400);
  }

  // ----------------------------------------------------
  // SECTION 3: IDEAS WORKSPACE & CAPTURE (03-ideas/)
  // ----------------------------------------------------
  console.log('📸 Auditing Section 03: Ideas Workspace & Capture...');
  // Click on "Ideas" tab
  const ideasTab = page.locator('button:has-text("Ideas")').first();
  if (await ideasTab.isVisible()) {
    await ideasTab.click();
    await page.waitForTimeout(600);
    await page.screenshot({
      path: path.join(ARTIFACTS_DIR, '03-ideas', 'ideas-workspace-tab.png'),
      fullPage: true,
    });
  }

  // Open "Quick Capture Idea" / "Capture Idea" button
  const captureIdeaBtn = page.locator('button:has-text("Capture Idea"), button:has-text("Quick Capture Idea")').first();
  if (await captureIdeaBtn.isVisible()) {
    await captureIdeaBtn.click();
    await page.waitForTimeout(600);

    // Empty capture drawer
    await page.screenshot({
      path: path.join(ARTIFACTS_DIR, '03-ideas', 'idea-capture-drawer-empty.png'),
    });

    // Fill in a realistic idea
    const titleInput = page.locator('input[placeholder*="e.g."]').first();
    const rawInput = page.locator('textarea[placeholder*="raw thought" i]').first();

    if (await titleInput.isVisible()) {
      await titleInput.fill('Self-Hosted Bookmarks & Read-Later Sync');
    }
    if (await rawInput.isVisible()) {
      await rawInput.fill('Create an offline bookmark synchronizer supporting Shaarli and Pocket formats, storing encrypted JSON locally in SQLite.');
    }
    await page.waitForTimeout(400);

    // Filled capture drawer
    await page.screenshot({
      path: path.join(ARTIFACTS_DIR, '03-ideas', 'idea-capture-drawer-filled.png'),
    });

    // Close the new idea drawer
    await page.keyboard.press('Escape');
    await page.waitForTimeout(500);
  }

  // Now test conversational refinement by clicking the "Refine" button on an existing idea card
  const refineBtn = page.locator('button:has-text("Refine")').first();
  if (await refineBtn.isVisible()) {
    await refineBtn.click();
    await page.waitForTimeout(800);
    await page.screenshot({
      path: path.join(ARTIFACTS_DIR, '03-ideas', 'idea-conversational-refinement.png'),
    });
    await page.keyboard.press('Escape');
    await page.waitForTimeout(500);
  }

  // ----------------------------------------------------
  // SECTION 4: OVERLAP REVIEW & RECOMMENDATIONS (04-recommendations/)
  // ----------------------------------------------------
  console.log('📸 Auditing Section 04: Overlap Review & Recommendations...');
  // Click "Review & Decide →" on the analyzed idea card
  const reviewDecideBtn = page.locator('button:has-text("Review & Decide")').first();
  if (await reviewDecideBtn.isVisible()) {
    await reviewDecideBtn.click();
    await page.waitForTimeout(800);

    // Full Overlap Review drawer
    await page.screenshot({
      path: path.join(ARTIFACTS_DIR, '04-recommendations', 'overlap-review-drawer-open.png'),
    });

    // Zoom in on similarity badge & decision buttons
    await page.screenshot({
      path: path.join(ARTIFACTS_DIR, '04-recommendations', 'overlap-high-similarity-badge.png'),
      clip: { x: 700, y: 80, width: 740, height: 420 },
    });

    // Focus on Accept / Override / Dismiss action buttons
    await page.screenshot({
      path: path.join(ARTIFACTS_DIR, '04-recommendations', 'overlap-review-actions.png'),
      clip: { x: 700, y: 460, width: 740, height: 420 },
    });

    await page.keyboard.press('Escape');
    await page.waitForTimeout(500);
  }

  // ----------------------------------------------------
  // SECTION 5: PROJECT COMPARISON (05-comparison/)
  // ----------------------------------------------------
  console.log('📸 Auditing Section 05: Project Comparison...');
  // Return to projects tab
  const projectsTab = page.locator('button:has-text("Projects")').first();
  if (await projectsTab.isVisible()) {
    await projectsTab.click();
    await page.waitForTimeout(500);
  }

  const compareBtn = page.locator('button[title="Compare Project"]').first();
  if (await compareBtn.isVisible()) {
    await compareBtn.click();
    await page.waitForTimeout(800);

    // Project comparison modal with default or selected projects
    await page.screenshot({
      path: path.join(ARTIFACTS_DIR, '05-comparison', 'project-comparison-modal-open.png'),
    });

    // Tech stack diff & overlap details
    await page.screenshot({
      path: path.join(ARTIFACTS_DIR, '05-comparison', 'project-comparison-details.png'),
      clip: { x: 150, y: 100, width: 1140, height: 700 },
    });

    await page.keyboard.press('Escape');
    await page.waitForTimeout(500);
  }

  // ----------------------------------------------------
  // SECTION 6: PROJECT DETAILS (06-project-details/)
  // ----------------------------------------------------
  console.log('📸 Auditing Section 06: Project Details...');
  // Click on the first project card
  const projectCard = page.locator('h3:has-text("Personal Desktop Hub")').first();
  if (await projectCard.isVisible()) {
    await projectCard.click();
    await page.waitForTimeout(800);

    // Project detail drawer overview
    await page.screenshot({
      path: path.join(ARTIFACTS_DIR, '06-project-details', 'project-detail-drawer-overview.png'),
    });

    // Milestones and tasks view
    const milestonesTab = page.locator('button:has-text("Milestones & Tasks")').first();
    if (await milestonesTab.isVisible()) {
      await milestonesTab.click();
      await page.waitForTimeout(500);
      await page.screenshot({
        path: path.join(ARTIFACTS_DIR, '06-project-details', 'project-detail-milestones-tasks.png'),
      });

      // Toggle a task checkbox
      const taskCheckbox = page.locator('button:has-text("Visual QA")').first();
      if (await taskCheckbox.isVisible()) {
        await taskCheckbox.click();
        await page.waitForTimeout(400);
        await page.screenshot({
          path: path.join(ARTIFACTS_DIR, '06-project-details', 'project-detail-task-toggle.png'),
        });
      }
    }

    await page.keyboard.press('Escape');
    await page.waitForTimeout(500);
  }

  // ----------------------------------------------------
  // SECTION 7: SETTINGS & SYSTEM (07-settings/)
  // ----------------------------------------------------
  console.log('📸 Auditing Section 07: Settings & System...');
  await page.goto(`${BASE_URL}/#/settings`, { waitUntil: 'networkidle' });
  await page.waitForSelector('text=System Settings');
  await page.waitForTimeout(800);

  await page.screenshot({
    path: path.join(ARTIFACTS_DIR, '07-settings', 'settings-page-full.png'),
    fullPage: true,
  });

  await page.screenshot({
    path: path.join(ARTIFACTS_DIR, '07-settings', 'settings-storage-security.png'),
    clip: { x: 0, y: 0, width: 1440, height: 650 },
  });

  // ----------------------------------------------------
  // SECTION 8: RUNTIME ERRORS & LOCALHOST INVESTIGATION (08-runtime-errors/)
  // ----------------------------------------------------
  console.log('📸 Auditing Section 08: Runtime Errors & Localhost Investigation...');

  // 8.1 Idea Form Validation Error State
  await page.goto(`${BASE_URL}/#/projects`, { waitUntil: 'networkidle' });
  const ideasTabForErr = page.locator('button:has-text("Ideas")').first();
  if (await ideasTabForErr.isVisible()) await ideasTabForErr.click();
  const captureBtnForErr = page.locator('button:has-text("Capture Idea"), button:has-text("Quick Capture Idea")').first();
  if (await captureBtnForErr.isVisible()) {
    await captureBtnForErr.click();
    await page.waitForTimeout(400);
    // Click save button without entering required title/raw_input
    const saveBtn = page.locator('button:has-text("Capture Idea")').last();
    if (await saveBtn.isVisible()) {
      await saveBtn.click();
      await page.waitForTimeout(400);
      await page.screenshot({
        path: path.join(ARTIFACTS_DIR, '08-runtime-errors', 'idea-form-validation-error.png'),
      });
    }
    await page.keyboard.press('Escape');
    await page.waitForTimeout(400);
  }

  // 8.2 Ollama Daemon Offline / Connection Refused State
  const offlineContext = await browser.newContext({ viewport: { width: 1440, height: 900 } });
  const offlinePage = await offlineContext.newPage();
  await offlinePage.addInitScript(() => {
    window.__TAURI_INTERNALS__ = {
      invoke: async (cmd) => {
        if (cmd === 'list_projects_cmd') return [];
        if (cmd === 'list_ideas_cmd') return [{
          id: "idea-offline",
          title: "Offline Test Idea",
          raw_input: "Testing local AI daemon disconnect behavior.",
          summary: "Testing connection refused handling.",
          problem_statement: "Demonstrating fallback.",
          target_audience: "Testing",
          status: "analyzed",
          converted_project_id: null,
          is_favorite: false,
          created_at: new Date().toISOString(),
          updated_at: new Date().toISOString(),
        }];
        if (cmd === 'get_latest_idea_analysis_cmd') {
          return {
            id: "analysis-offline",
            idea_id: "idea-offline",
            recommendation: "feature",
            primary_matched_project_id: null,
            confidence: 0.50,
            reasoning: "Local AI inference failed: Ollama daemon unreachable at http://127.0.0.1:11434 (Connection refused). Successfully fell back to deterministic heuristic rules engine.",
            matched_features: JSON.stringify(["Offline Fallback", "Deterministic Engine"]),
            deterministic_score: 0.50,
            semantic_score: null,
            provider_used: "deterministic (fallback)",
            status: "pending",
            created_at: new Date().toISOString(),
          };
        }
        if (cmd === 'get_app_info') return { name: "Personal Desktop Hub", version: "0.5.0", target_os: "linux", environment: "Arch Linux / Wayland", timestamp: "" };
        if (cmd === 'check_health') return { status: "healthy", db_connected: true, session_count: 1, message: "OK" };
        if (cmd === 'get_database_status') return { path: "/mock.db", session_count: 1, event_count: 1, metadata: {} };
        return null;
      }
    };
  });
  await offlinePage.goto(`${BASE_URL}/#/projects`, { waitUntil: 'networkidle' });
  const offIdeasTab = offlinePage.locator('button:has-text("Ideas")').first();
  if (await offIdeasTab.isVisible()) {
    await offIdeasTab.click();
    await offlinePage.waitForTimeout(500);
    const reviewBtn = offlinePage.locator('button:has-text("Review & Decide")').first();
    if (await reviewBtn.isVisible()) {
      await reviewBtn.click();
      await offlinePage.waitForTimeout(600);
      await offlinePage.screenshot({
        path: path.join(ARTIFACTS_DIR, '08-runtime-errors', 'ollama-connection-refused-error.png'),
      });
    }
  }
  await offlineContext.close();

  // ----------------------------------------------------
  // SECTION 9: VERIFY OTHER MODULES (REGRESSION AUDIT)
  // ----------------------------------------------------
  console.log('📸 Auditing Other Modules (Regression Check)...');
  const otherModules = ['games', 'movies', 'series', 'anime', 'books', 'websites'];
  for (const mod of otherModules) {
    await page.goto(`${BASE_URL}/#/${mod}`, { waitUntil: 'networkidle' });
    await page.waitForTimeout(400);
    await page.screenshot({
      path: path.join(ARTIFACTS_DIR, '01-dashboard', `module-${mod}.png`),
      clip: { x: 0, y: 0, width: 1440, height: 800 },
    });
  }

  await browser.close();

  console.log('✅ QA Automation Suite Finished Successfully!');
  console.log('Total Console logs captured:', consoleLogs.length);
  console.log('Total Uncaught page errors:', uncaughtErrors.length);
}

runQASuite().catch(err => {
  console.error('QA Automation failed:', err);
  process.exit(1);
});
