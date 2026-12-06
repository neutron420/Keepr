export interface VaultStatus {
  exists: boolean;
  vault_path: string;
  is_unlocked: boolean;
  format_version?: number;
  schema_version?: number;
  generation?: number;
  created_at?: number;
  updated_at?: number;
  project_count: number;
  auto_lock_seconds: number;
  windows_hello_enabled?: boolean;
  windows_hello_available?: boolean;
  windows_hello_provider?: string;
  windows_hello_reason?: string;
}

export interface WindowsHelloStatus {
  available: boolean;
  enabled: boolean;
  enrolled_at?: number;
  provider_name?: string;
  unavailable_reason?: string;
}

export interface SetupResult {
  vault_id: string;
  recovery_code: string;
}

export interface Project {
  id: string;
  name: string;
  description?: string;
  created_at: number;
  updated_at: number;
  environments: string[];
  env_counts?: Record<string, number>;
  secret_count: number;
}

export interface SecretSummary {
  id: string;
  key: string;
  is_secret: boolean;
  category?: string;
  updated_at: number;
  masked_value: string;
  raw_length: number;
}

export interface IntegrityReport {
  valid_magic: boolean;
  valid_envelope: boolean;
  valid_header_cbor: boolean;
  valid_header_hash: boolean | null;
  valid_payload_auth: boolean | null;
  error_message?: string;
}

export interface LatencyPoint {
  timestamp: number;
  p99: number;
  p95: number;
  p75: number;
  p50: number;
}

export interface EnvironmentTier {
  name: string;
  label: string;
  count: number;
}

export interface VaultGrowthPoint {
  timestamp: number;
  actual: number;
  target: number;
}

export interface DashboardMetrics {
  latency_series: LatencyPoint[];
  total_variables: number;
  total_secrets: number;
  total_configs: number;
  project_count: number;
  vault_generation: number;
  vault_size_bytes: number;
  environment_tiers: EnvironmentTier[];
  growth_series: VaultGrowthPoint[];
}
