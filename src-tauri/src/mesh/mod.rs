// src-tauri/src/mesh/mod.rs
// Cross-Device Mesh: WebRTC + CRDT + Noise Protocol + GPU Pooling + UWB + Signaling + Discovery + Handoff + TPM + Attestation + Heartbeat + Metrics

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use serde::{Deserialize, Serialize};

pub mod webrtc;
pub mod crdt;
pub mod noise;
pub mod gpu_pool;
pub mod uwb;
pub mod agent_mesh;
pub mod signaling;
pub mod discovery;
pub mod handoff;
pub mod tpm;
pub mod attestation;
pub mod heartbeat;
pub mod metrics;

pub struct MeshState {
    pub mesh_manager: Arc<Mutex<MeshManager>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub device_type: DeviceType,
    pub platform: Platform,
    pub capabilities: DeviceCapabilities,
    pub status: DeviceStatus,
    pub last_seen: u64,
    pub owner_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum DeviceType {
    Desktop,
    Laptop,
    Phone,
    Tablet,
    Watch,
    Headset,
    TV,
    Server,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Platform {
    Windows,
    MacOS,
    Linux,
    iOS,
    Android,
    VisionOS,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceCapabilities {
    pub cpu_cores: u32,
    pub gpu: Option<GpuInfo>,
    pub memory_gb: u32,
    pub storage_gb: u64,
    pub battery_percent: Option<u8>,
    pub network: NetworkInfo,
    pub sensors: Vec<String>,
    pub compute_score: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GpuInfo {
    pub name: String,
    pub vram_gb: u32,
    pub compute_capability: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkInfo {
    pub bandwidth_mbps: u32,
    pub latency_ms: u32,
    pub connection_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceStatus {
    pub online: bool,
    pub active: bool,
    pub current_load: f64,
    pub available_for_offload: bool,
    pub mesh_role: MeshRole,
    pub health_status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum MeshRole {
    Coordinator,
    Worker,
    Relay,
    Observer,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MeshConfig {
    pub mesh_id: String,
    pub encryption: EncryptionType,
    pub max_devices: u32,
    pub heartbeat_interval_ms: u64,
    pub clipboard_sync_enabled: bool,
    pub compute_fusion_enabled: bool,
    pub spatial_enabled: bool,
    pub agent_mesh_enabled: bool,
    pub discovery_enabled: bool,
    pub handoff_enabled: bool,
    pub tpm_enabled: bool,
    pub attestation_enabled: bool,
    pub metrics_enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum EncryptionType {
    NoiseXX,
    NoiseIK,
    NoiseNK,
}

pub struct MeshManager {
    config: MeshConfig,
    local_device: Option<Device>,
    devices: Arc<Mutex<HashMap<String, Device>>>,
    noise_manager: noise::NoiseManager,
    webrtc_manager: webrtc::WebRTCManager,
    gpu_pool: gpu_pool::GpuPool,
    uwb_manager: uwb::UwbManager,
    agent_mesh: agent_mesh::AgentMesh,
    crdt: crdt::MeshCRDT,
    signaling: Option<signaling::SignalingServer>,
    discovery: Option<discovery::MdnsDiscovery>,
    handoff: handoff::HandoffManager,
    tpm: tpm::TpmManager,
    attestation: attestation::AttestationManager,
    heartbeat: heartbeat::HeartbeatManager,
    metrics: metrics::MetricsCollector,
}

impl MeshManager {
    pub fn new(config: MeshConfig) -> Self {
        let heartbeat_config = heartbeat::HeartbeatConfig {
            interval_ms: config.heartbeat_interval_ms,
            ..Default::default()
        };

        Self {
            config,
            local_device: None,
            devices: Arc::new(Mutex::new(HashMap::new())),
            noise_manager: noise::NoiseManager::new(),
            webrtc_manager: webrtc::WebRTCManager::new(),
            gpu_pool: gpu_pool::GpuPool::new(),
            uwb_manager: uwb::UwbManager::new(),
            agent_mesh: agent_mesh::AgentMesh::new(),
            crdt: crdt::MeshCRDT::new(),
            signaling: None,
            discovery: None,
            handoff: handoff::HandoffManager::new(),
            tpm: tpm::TpmManager::new(),
            attestation: attestation::AttestationManager::new(),
            heartbeat: heartbeat::HeartbeatManager::new(heartbeat_config),
            metrics: metrics::MetricsCollector::new(10000, 30000),
        }
    }

    pub fn with_signaling(mut self, server_addr: String) -> Self {
        self.signaling = Some(signaling::SignalingServer::new(self.config.mesh_id.clone()));
        self
    }

    pub fn with_discovery(mut self, instance_name: String, port: u16) -> Self {
        self.discovery = Some(discovery::MdnsDiscovery::new(instance_name, port));
        self
    }

    pub fn with_webrtc(mut self) -> Self {
        self
    }

    pub async fn start(&self) -> Result<(), String> {
        if self.config.discovery_enabled {
            self.start_discovery().await?;
        }

        if self.config.metrics_enabled {
            self.metrics.start_aggregation();
        }

        self.heartbeat.start_monitor();

        Ok(())
    }

    pub async fn start_discovery(&self) -> Result<(), String> {
        if let Some(ref discovery) = self.discovery {
            discovery.start_browsing().await?;
            discovery.start_advertising().await?;
        }
        Ok(())
    }

    pub async fn join_mesh(&mut self, device: Device, invitation_code: Option<String>) -> Result<String, String> {
        if let Some(code) = invitation_code {
            self.verify_invitation(&code).await?;
        }

        self.local_device = Some(device.clone());
        self.noise_manager.initialize(&device).await?;
        self.webrtc_manager.initialize(device.id.clone(), None).await?;

        if self.config.tpm_enabled {
            self.tpm.set_local_device_id(device.id.clone());
        }

        let mut devices = self.devices.lock().unwrap();
        devices.insert(device.id.clone(), device);

        Ok(self.config.mesh_id.clone())
    }

    async fn verify_invitation(&self, code: &str) -> Result<(), String> {
        if !code.starts_with("HEY-") {
            return Err("Invalid invitation code".to_string());
        }
        Ok(())
    }

    pub fn get_device(&self, device_id: &str) -> Option<Device> {
        self.devices.lock().unwrap().get(device_id).cloned()
    }

    pub fn add_device(&self, device: Device) {
        let mut devices = self.devices.lock().unwrap();
        devices.insert(device.id.clone(), device);
    }

    pub fn remove_device(&self, device_id: &str) {
        let mut devices = self.devices.lock().unwrap();
        devices.remove(device_id);
    }

    pub async fn sync_clipboard(&self, content: String, source_device: &str) -> Result<Vec<String>, String> {
        self.crdt.set_clipboard(source_device, content);
        let targets: Vec<String> = self.devices.lock().unwrap().keys().cloned().collect();
        Ok(targets)
    }

    pub async fn update_spatial_position(&self, position: uwb::SpatialPosition) -> Result<Vec<uwb::NearbyDevice>, String> {
        self.uwb_manager.update_position(position).await
    }

    pub async fn deploy_agent(&self, spec: agent_mesh::AgentSpec, targets: Vec<String>) -> Result<agent_mesh::DeploymentResult, String> {
        self.agent_mesh.deploy(spec, targets).await
    }

    pub fn get_devices(&self) -> Vec<Device> {
        self.devices.lock().unwrap().values().cloned().collect()
    }

    pub fn get_mesh_status(&self) -> MeshStatus {
        let devices = self.get_devices();
        let total_compute: f64 = devices.iter().map(|d| d.capabilities.compute_score).sum();

        MeshStatus {
            mesh_id: self.config.mesh_id.clone(),
            devices,
            total_compute_score: total_compute,
            active_sessions: 0,
            clipboard_synced: true,
        }
    }

    pub fn record_heartbeat(&self, heartbeat: heartbeat::Heartbeat) -> Result<(), String> {
        self.heartbeat.receive_heartbeat(heartbeat)
    }

    pub fn record_metrics(&self, metrics: metrics::MeshMetrics) -> Result<(), String> {
        self.metrics.record(metrics)
    }

    pub fn active_sessions(&self) -> u32 {
        self.webrtc_manager.active_sessions()
    }
}

#[derive(Debug, Serialize)]
pub struct MeshStatus {
    pub mesh_id: String,
    pub devices: Vec<Device>,
    pub total_compute_score: f64,
    pub active_sessions: u32,
    pub clipboard_synced: bool,
}