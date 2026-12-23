import React, { Suspense, lazy, useState, useEffect, useCallback } from "react";
import { listen } from "@tauri-apps/api/event";
import { toast } from "sonner";
import { VaultStatus, Project, SecretSummary, DashboardMetrics } from "./types";
import { api, isTauriEnvironment } from "./api";
import AuthForm from "./components/ui/auth-form";
import { SecretModal } from "./components/SecretModal";
import { ProjectModal } from "./components/ProjectModal";
import { EnvImportExportModal } from "./components/EnvImportExportModal";
import { ConfirmDialog } from "./components/ConfirmDialog";

const OnboardingView = lazy(() => import("./components/OnboardingView"));
const DashboardShell = lazy(() =>
  import("./components/DashboardShell").then((mod) => ({ default: mod.DashboardShell }))
);

type PendingDelete =
  | { kind: "project"; name: string }
  | { kind: "secret"; key: string; projectName: string; envName: string }
  | null;

export const App: React.FC = () => {
  const [status, setStatus] = useState<VaultStatus | null>(null);
  const [loading, setLoading] = useState(true);
  const [showOnboarding, setShowOnboarding] = useState(true);
  const [projects, setProjects] = useState<Project[]>([]);
  const [selectedProject, setSelectedProject] = useState<Project | null>(null);
  const [activeEnv, setActiveEnv] = useState<string>("development");
  const [secrets, setSecrets] = useState<SecretSummary[]>([]);
  const [metrics, setMetrics] = useState<DashboardMetrics | null>(null);

  const [isProjectModalOpen, setIsProjectModalOpen] = useState(false);
  const [isSecretModalOpen, setIsSecretModalOpen] = useState(false);
  const [editingSecret, setEditingSecret] = useState<SecretSummary | null>(null);
  const [isImportExportOpen, setIsImportExportOpen] = useState(false);
  const [importExportMode, setImportExportMode] = useState<"import" | "export">("import");
  const [pendingDelete, setPendingDelete] = useState<PendingDelete>(null);
  const [isDeletingTarget, setIsDeletingTarget] = useState(false);

  const clearClientVaultState = useCallback(() => {
    setProjects([]);
    setSelectedProject(null);
    setSecrets([]);
    setMetrics(null);
    setEditingSecret(null);
    setIsSecretModalOpen(false);
    setIsProjectModalOpen(false);
    setIsImportExportOpen(false);
    setPendingDelete(null);
  }, []);

  const refreshStatus = useCallback(async () => {
    try {
      const s = await api.getStatus();
      setStatus(s);
      if (!s.is_unlocked) {
        clearClientVaultState();
      }
      return s;
    } catch (err) {
      console.error("Status fetch failed:", err);
      return null;
    } finally {
      setLoading(false);
    }
  }, [clearClientVaultState]);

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

  useEffect(() => {
    refreshStatus();
  }, [refreshStatus]);

  useEffect(() => {
    if (status?.is_unlocked) {
      loadProjects().then(() => loadMetrics());
    }
  }, [status?.is_unlocked, loadProjects, loadMetrics]);

  useEffect(() => {
    if (status?.is_unlocked && selectedProject) {
      loadSecrets().then(() => loadMetrics());
    }
  }, [status?.is_unlocked, selectedProject, activeEnv, loadSecrets, loadMetrics]);

  useEffect(() => {
    const handleFocus = () => {
      refreshStatus().then((s) => {
        if (s?.is_unlocked) {
          loadProjects();
          loadSecrets();
          loadMetrics();
        }
      });
    };
    window.addEventListener("focus", handleFocus);
    return () => window.removeEventListener("focus", handleFocus);
  }, [refreshStatus, loadProjects, loadSecrets, loadMetrics]);

  const handleLock = useCallback(async () => {
    try {
      await api.lockVault();
      clearClientVaultState();
      setShowOnboarding(false);
      await refreshStatus();
    } catch (err) {
      console.error("Lock error:", err);
    }
  }, [clearClientVaultState, refreshStatus]);

  useEffect(() => {
    if (!isTauriEnvironment()) return;
    let unlisten: (() => void) | undefined;
    listen<string>("vault://locked", (event) => {
      clearClientVaultState();
      setShowOnboarding(false);
      refreshStatus();
      if (event.payload === "idle_timeout") {
        toast.info("Vault auto-locked due to inactivity.");
      } else if (event.payload && event.payload !== "manual" && event.payload !== "reset") {
        toast.info("Vault locked on Windows session change.");
      }
    }).then((fn) => {
      unlisten = fn;
    });

    return () => {
      if (unlisten) unlisten();
    };
  }, [clearClientVaultState, refreshStatus]);

  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "l") {
        e.preventDefault();
        handleLock();
      }
    };
    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [handleLock]);

  const handleCreateProject = async (name: string, description?: string) => {
    try {
      await api.createProject(name, description);
      setIsProjectModalOpen(false);
      await loadProjects();
      await refreshStatus();
      await loadMetrics();
      toast.success(`Project '${name}' created`);
    } catch (err) {
      toast.error("Failed to create project", { description: String(err) });
    }
  };

  const handleDeleteProject = useCallback((name: string) => {
    setPendingDelete({ kind: "project", name });
  }, []);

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
      toast.error("Failed to save secret", { description: String(err) });
    }
  };

  const handleDeleteSecret = useCallback(
    (key: string) => {
      if (!selectedProject) return;
      setPendingDelete({
        kind: "secret",
        key,
        projectName: selectedProject.name,
        envName: activeEnv,
      });
    },
    [selectedProject, activeEnv]
  );

  const handleConfirmDelete = async () => {
    if (!pendingDelete) return;
    try {
      setIsDeletingTarget(true);
      if (pendingDelete.kind === "project") {
        await api.deleteProject(pendingDelete.name);
        await loadProjects();
        await refreshStatus();
        await loadMetrics();
        toast.success(`Project '${pendingDelete.name}' deleted`);
      } else {
        await api.deleteSecret(
          pendingDelete.projectName,
          pendingDelete.envName,
          pendingDelete.key
        );
        await loadSecrets();
        await loadProjects();
        await refreshStatus();
        await loadMetrics();
        toast.success(`Secret '${pendingDelete.key}' deleted`);
      }
      setPendingDelete(null);
    } catch (err) {
      toast.error(
        pendingDelete.kind === "project"
          ? "Failed to delete project"
          : "Failed to delete secret",
        { description: String(err) }
      );
    } finally {
      setIsDeletingTarget(false);
    }
  };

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

  if (!status || !status.exists || !status.is_unlocked) {
    if (showOnboarding) {
      return (
        <Suspense fallback={<div className="min-h-screen w-screen bg-background" />}>
          <OnboardingView
            vaultExists={Boolean(status?.exists)}
            onStart={() => setShowOnboarding(false)}
          />
        </Suspense>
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

  return (
    <div className="h-screen w-screen overflow-hidden bg-sidebar text-foreground">
      <Suspense fallback={<div className="h-screen w-screen bg-sidebar" />}>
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
        onRefreshStatus={refreshStatus}
        onLock={handleLock}
      />
      </Suspense>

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

      <ConfirmDialog
        isOpen={pendingDelete !== null}
        onClose={() => setPendingDelete(null)}
        onConfirm={handleConfirmDelete}
        isSubmitting={isDeletingTarget}
        badgeLabel={
          pendingDelete?.kind === "project" ? "Delete Project" : "Delete Secret"
        }
        title={
          pendingDelete?.kind === "project"
            ? `Delete '${pendingDelete.name}'?`
            : `Delete '${pendingDelete?.key ?? ""}'?`
        }
        description={
          pendingDelete?.kind === "project"
            ? `This will permanently remove project '${pendingDelete.name}' and all of its encrypted secrets across every environment.`
            : `This will permanently remove secret '${pendingDelete?.key ?? ""}' from '${pendingDelete?.projectName ?? ""}' (${pendingDelete?.envName ?? ""}).`
        }
        confirmLabel={
          pendingDelete?.kind === "project" ? "Delete Project" : "Delete Secret"
        }
      />
    </div>
  );
};

export default App;
