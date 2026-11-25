import React, { useState, useEffect, useCallback } from "react";
import { VaultStatus, Project, SecretSummary, DashboardMetrics } from "./types";
import { api } from "./api";
import { DashboardShell } from "./components/DashboardShell";
import AuthForm from "./components/ui/auth-form";
import OnboardingView from "./components/OnboardingView";
import { SecretModal } from "./components/SecretModal";
import { ProjectModal } from "./components/ProjectModal";
import { EnvImportExportModal } from "./components/EnvImportExportModal";
import { SettingsModal } from "./components/SettingsModal";
import { AuditModal } from "./components/AuditModal";

export const App: React.FC = () => {
  const [status, setStatus] = useState<VaultStatus | null>(null);
  const [loading, setLoading] = useState(true);
  const [showOnboarding, setShowOnboarding] = useState(true);
  const [projects, setProjects] = useState<Project[]>([]);
  const [selectedProject, setSelectedProject] = useState<Project | null>(null);
  const [activeEnv, setActiveEnv] = useState<string>("development");
  const [secrets, setSecrets] = useState<SecretSummary[]>([]);
  const [metrics, setMetrics] = useState<DashboardMetrics | null>(null);

  // Modals
  const [isSettingsOpen, setIsSettingsOpen] = useState(false);
  const [isAuditOpen, setIsAuditOpen] = useState(false);
  const [isProjectModalOpen, setIsProjectModalOpen] = useState(false);
  const [isSecretModalOpen, setIsSecretModalOpen] = useState(false);
  const [editingSecret, setEditingSecret] = useState<SecretSummary | null>(null);
  const [isImportExportOpen, setIsImportExportOpen] = useState(false);
  const [importExportMode, setImportExportMode] = useState<"import" | "export">("import");

  const refreshStatus = useCallback(async () => {
    try {
      const s = await api.getStatus();
      setStatus(s);
      return s;
    } catch (err) {
      console.error("Status fetch failed:", err);
      return null;
    } finally {
      setLoading(false);
    }
  }, []);

  const loadProjects = useCallback(async () => {
    try {
      const projs = await api.getProjects();
      setProjects(projs);
      if (projs.length > 0) {
        setSelectedProject((prev) => {
          if (prev && projs.some((p) => p.id === prev.id)) {
            return projs.find((p) => p.id === prev.id) || projs[0];
          }
          return projs[0];
        });
      } else {
        setSelectedProject(null);
      }
    } catch (err) {
      console.error("Failed to load projects:", err);
    }
  }, []);

  const loadSecrets = useCallback(async () => {
    if (!selectedProject) {
      setSecrets([]);
      return;
    }
    try {
      const list = await api.getSecrets(selectedProject.name, activeEnv);
      setSecrets(list);
    } catch (err) {
      console.error("Failed to load secrets:", err);
      setSecrets([]);
    }
  }, [selectedProject, activeEnv]);

  const loadMetrics = useCallback(async () => {
    try {
      const m = await api.getDashboardMetrics();
      setMetrics(m);
    } catch (err) {
      console.error("Failed to load dashboard metrics:", err);
    }
  }, []);

  // Initial load
  useEffect(() => {
    refreshStatus();
  }, [refreshStatus]);

  // When vault is unlocked, load projects and live telemetry metrics
  useEffect(() => {
    if (status?.is_unlocked) {
      loadProjects().then(() => loadMetrics());
    }
  }, [status?.is_unlocked, loadProjects, loadMetrics]);

  // When selected project or active env changes, load secrets and refresh latency telemetry
  useEffect(() => {
    if (status?.is_unlocked && selectedProject) {
      loadSecrets().then(() => loadMetrics());
    }
  }, [status?.is_unlocked, selectedProject, activeEnv, loadSecrets, loadMetrics]);

  // Keyboard shortcut Ctrl+L / Cmd+L to lock vault
  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "l") {
        e.preventDefault();
        handleLock();
      }
    };
    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, []);

  const handleLock = async () => {
    try {
      await api.lockVault();
      setShowOnboarding(false);
      await refreshStatus();
    } catch (err) {
      console.error("Lock error:", err);
    }
  };

  const handleCreateProject = async (name: string, description?: string) => {
    try {
      await api.createProject(name, description);
      setIsProjectModalOpen(false);
      await loadProjects();
      await refreshStatus();
      await loadMetrics();
    } catch (err) {
      alert("Failed to create project: " + err);
    }
  };

  const handleDeleteProject = async (name: string) => {
    try {
      await api.deleteProject(name);
      await loadProjects();
      await refreshStatus();
      await loadMetrics();
    } catch (err) {
      alert("Failed to delete project: " + err);
    }
  };

  const handleSaveSecret = async (
    key: string,
    value: string,
    isSecret: boolean,
    category?: string
  ) => {
    if (!selectedProject) return;
    try {
      await api.setSecret(
        selectedProject.name,
        activeEnv,
        key,
        value,
        isSecret,
        category
      );
      setIsSecretModalOpen(false);
      setEditingSecret(null);
      await loadSecrets();
      await loadProjects();
      await refreshStatus();
      await loadMetrics();
    } catch (err) {
      alert("Failed to save secret: " + err);
    }
  };

  const handleDeleteSecret = async (key: string) => {
    if (!selectedProject) return;
    try {
      await api.deleteSecret(selectedProject.name, activeEnv, key);
      await loadSecrets();
      await loadProjects();
      await refreshStatus();
      await loadMetrics();
    } catch (err) {
      alert("Failed to delete secret: " + err);
    }
  };

  // Render loading screen
  if (loading) {
    return (
      <div className="min-h-screen bg-[#f8fafc] flex items-center justify-center">
        <div className="flex flex-col items-center gap-3">
          <div className="w-12 h-12 rounded-2xl overflow-hidden border border-slate-200 shadow-md flex items-center justify-center animate-pulse bg-white">
            <img src="/logo.png" alt="Keepr Logo" className="w-full h-full object-cover" />
          </div>
          <span className="text-xs text-slate-500 font-medium">Loading Keepr...</span>
        </div>
      </div>
    );
  }

  // 1. Onboarding -> 2. Auth Screen (Create Account / Sign in over ShaderBackground)
  if (!status || !status.exists || !status.is_unlocked) {
    if (showOnboarding) {
      return (
        <OnboardingView
          vaultExists={Boolean(status?.exists)}
          onStart={() => setShowOnboarding(false)}
        />
      );
    }
    return (
      <AuthForm
        status={status}
        initialMode={status?.exists ? "login" : "register"}
        onSuccess={refreshStatus}
        onBack={() => setShowOnboarding(true)}
      />
    );
  }

  // 3. Vault is unlocked -> Main Workspace
  return (
    <div className="h-screen w-screen overflow-hidden bg-sidebar text-foreground">
      <DashboardShell
        status={status}
        projects={projects}
        selectedProject={selectedProject}
        activeEnv={activeEnv}
        secrets={secrets}
        metrics={metrics}
        onSelectProject={(p) => {
          setSelectedProject(p);
          setActiveEnv("development");
        }}
        onSelectEnv={(env) => setActiveEnv(env)}
        onNewProject={() => setIsProjectModalOpen(true)}
        onDeleteProject={handleDeleteProject}
        onAddSecret={() => {
          setEditingSecret(null);
          setIsSecretModalOpen(true);
        }}
        onEditSecret={(s) => {
          setEditingSecret(s);
          setIsSecretModalOpen(true);
        }}
        onDeleteSecret={handleDeleteSecret}
        onImportEnv={() => {
          setImportExportMode("import");
          setIsImportExportOpen(true);
        }}
        onExportEnv={() => {
          setImportExportMode("export");
          setIsImportExportOpen(true);
        }}
        onSecretActivity={loadMetrics}
        onLock={handleLock}
        onOpenSettings={() => setIsSettingsOpen(true)}
        onOpenAudit={() => setIsAuditOpen(true)}
      />

      {/* Modals */}
      <SecretModal
        isOpen={isSecretModalOpen}
        onClose={() => {
          setIsSecretModalOpen(false);
          setEditingSecret(null);
        }}
        onSave={handleSaveSecret}
        editingSecret={editingSecret}
        projectName={selectedProject?.name || ""}
        envName={activeEnv}
      />

      <ProjectModal
        isOpen={isProjectModalOpen}
        onClose={() => setIsProjectModalOpen(false)}
        onCreate={handleCreateProject}
      />

      <EnvImportExportModal
        isOpen={isImportExportOpen}
        initialMode={importExportMode}
        onClose={() => setIsImportExportOpen(false)}
        projectName={selectedProject?.name || ""}
        envName={activeEnv}
        onImportComplete={() => {
          loadSecrets();
          loadProjects();
          refreshStatus();
          loadMetrics();
        }}
      />

      <SettingsModal
        isOpen={isSettingsOpen}
        onClose={() => setIsSettingsOpen(false)}
        status={status}
        onRefreshStatus={refreshStatus}
      />

      <AuditModal
        isOpen={isAuditOpen}
        onClose={() => setIsAuditOpen(false)}
      />
    </div>
  );
};

export default App;
