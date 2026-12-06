import { invoke } from "@tauri-apps/api/core";
import {
  VaultStatus,
  WindowsHelloStatus,
  SetupResult,
  Project,
  SecretSummary,
  IntegrityReport,
  DashboardMetrics,
} from "./types";

export const isTauriEnvironment = (): boolean => {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
};

async function safeInvoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (!isTauriEnvironment()) {
    throw new Error(
      "Keepr is running inside a regular web browser (Chrome). Please launch the native desktop application ('keepr-desktop.exe' or 'npm run tauri dev') so Keepr can access its local cryptographic engine."
    );
  }
  return await invoke<T>(cmd, args);
}

export function copySensitiveText(value: string): Promise<void> {
  return safeInvoke<void>("copy_sensitive_text", { value });
}

export const api = {
  getStatus: async (): Promise<VaultStatus> => {
    if (!isTauriEnvironment()) {
      return {
        exists: false,
        is_unlocked: false,
        vault_path: "Desktop Application Required",
        project_count: 0,
        auto_lock_seconds: 900,
        windows_hello_enabled: false,
        windows_hello_available: false,
      };
    }
    return await safeInvoke<VaultStatus>("get_vault_status");
  },

  getWindowsHelloStatus: async (): Promise<WindowsHelloStatus> => {
    if (!isTauriEnvironment()) {
      return {
        available: false,
        enabled: false,
        unavailable_reason: "Windows Hello is only available inside Keepr desktop.",
      };
    }
    return await safeInvoke<WindowsHelloStatus>("get_windows_hello_status");
  },

  enableWindowsHello: async (
    masterPassword: string,
    keyFilePath?: string
  ): Promise<void> => {
    return await safeInvoke<void>("enable_windows_hello", {
      masterPassword,
      keyFilePath: keyFilePath || null,
    });
  },

  disableWindowsHello: async (): Promise<void> => {
    return await safeInvoke<void>("disable_windows_hello");
  },

  unlockWithWindowsHello: async (): Promise<void> => {
    return await safeInvoke<void>("unlock_with_windows_hello");
  },

  setupVault: async (
    password: string,
    keyFilePath?: string
  ): Promise<SetupResult> => {
    return await safeInvoke<SetupResult>("setup_vault", {
      password,
      keyFilePath: keyFilePath || null,
    });
  },

  unlockVault: async (
    password?: string,
    keyFilePath?: string,
    recoveryCode?: string
  ): Promise<void> => {
    return await safeInvoke<void>("unlock_vault", {
      password: password || null,
      keyFilePath: keyFilePath || null,
      recoveryCode: recoveryCode || null,
    });
  },

  lockVault: async (): Promise<void> => {
    return await safeInvoke<void>("lock_vault");
  },

  getProjects: async (): Promise<Project[]> => {
    return await safeInvoke<Project[]>("get_projects");
  },

  createProject: async (
    name: string,
    description?: string
  ): Promise<void> => {
    return await safeInvoke<void>("create_project", {
      name,
      description: description || null,
    });
  },

  deleteProject: async (projectName: string): Promise<void> => {
    return await safeInvoke<void>("delete_project", { projectName });
  },

  getSecrets: async (
    projectName: string,
    envName: string
  ): Promise<SecretSummary[]> => {
    return await safeInvoke<SecretSummary[]>("get_secrets", {
      projectName,
      envName,
    });
  },

  revealSecret: async (
    projectName: string,
    envName: string,
    key: string
  ): Promise<string> => {
    return await safeInvoke<string>("reveal_secret", {
      projectName,
      envName,
      key,
    });
  },

  setSecret: async (
    projectName: string,
    envName: string,
    key: string,
    value: string,
    isSecret: boolean,
    category?: string
  ): Promise<void> => {
    return await safeInvoke<void>("set_secret", {
      projectName,
      envName,
      key,
      value,
      isSecret,
      category: category || null,
    });
  },

  deleteSecret: async (
    projectName: string,
    envName: string,
    key: string
  ): Promise<void> => {
    return await safeInvoke<void>("delete_secret", {
      projectName,
      envName,
      key,
    });
  },

  importEnv: async (
    projectName: string,
    envName: string,
    content: string,
    overwrite: boolean
  ): Promise<number> => {
    return await safeInvoke<number>("import_env", {
      projectName,
      envName,
      content,
      overwrite,
    });
  },

  exportEnv: async (
    projectName: string,
    envName: string
  ): Promise<string> => {
    return await safeInvoke<string>("export_env", {
      projectName,
      envName,
    });
  },

  changePassword: async (
    oldPassword: string,
    newPassword: string
  ): Promise<void> => {
    return await safeInvoke<void>("change_master_password", {
      oldPassword,
      newPassword,
    });
  },

  rotateRecoveryCode: async (): Promise<string> => {
    return await safeInvoke<string>("rotate_recovery_code");
  },

  createBackup: async (backupPath?: string): Promise<string> => {
    return await safeInvoke<string>("create_backup", {
      backupPath: backupPath || null,
    });
  },

  resetVault: async (): Promise<void> => {
    return await safeInvoke<void>("reset_vault");
  },

  verifyIntegrity: async (): Promise<IntegrityReport> => {
    return await safeInvoke<IntegrityReport>("verify_integrity");
  },

  getDashboardMetrics: async (): Promise<DashboardMetrics> => {
    return await safeInvoke<DashboardMetrics>("get_dashboard_metrics");
  },
};
