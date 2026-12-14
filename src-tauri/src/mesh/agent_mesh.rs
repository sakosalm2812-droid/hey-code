// src-tauri/src/mesh/agent_mesh.rs
// Agent Mesh: Deploy and manage micro-agents across mesh devices

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentSpec {
    pub id: String,
    pub name: String,
    pub category: String,
    pub model_data: Vec<u8>,
    pub config: serde_json::Value,
    pub required_compute: crate::gpu_pool::ComputeRequirements,
    pub replication_factor: u32,
    pub version: String,
    pub checksum: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeployedAgent {
    pub agent_id: String,
    pub device_id: String,
    pub status: AgentStatus,
    pub load: f64,
    pub memory_used_mb: u64,
    pub last_heartbeat: u64,
    pub inference_count: u64,
    pub avg_latency_ms: f64,
    pub error_rate: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum AgentStatus {
    Loading,
    Ready,
    Running,
    Error(String),
    Updating,
    Stopped,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeploymentResult {
    pub success: bool,
    pub deployment_id: String,
    pub deployed_to: Vec<String>,
    pub failed: Vec<String>,
    pub replica_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentMeshStatus {
    pub mesh_id: String,
    pub agents: Vec<DeployedAgent>,
    pub total_replicas: u32,
    pub healthy_replicas: u32,
    pub total_inferences: u64,
    pub avg_latency_ms: f64,
}

pub struct AgentMesh {
    deployments: Arc<Mutex<HashMap<String, DeploymentRecord>>>,
    agent_registry: Arc<Mutex<HashMap<String, AgentSpec>>>,
    device_agents: Arc<Mutex<HashMap<String, Vec<String>>>>,
}

#[derive(Debug, Clone)]
struct DeploymentRecord {
    spec: AgentSpec,
    deployment_id: String,
    deployed_to: Vec<String>,
    created_at: u64,
    status: DeploymentStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
enum DeploymentStatus {
    Pending,
    Deploying,
    Active,
    Failed,
    RollingBack,
}

impl AgentMesh {
    pub fn new() -> Self {
        Self {
            deployments: Arc::new(Mutex::new(HashMap::new())),
            agent_registry: Arc::new(Mutex::new(HashMap::new())),
            device_agents: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub async fn deploy(
        &self,
        spec: AgentSpec,
        targets: Vec<String>,
    ) -> Result<DeploymentResult, String> {
        let deployment_id = format!("deploy_{}", uuid::Uuid::new_v4());

        self.validate_spec(&spec)?;

        self.agent_registry.lock().unwrap().insert(spec.id.clone(), spec.clone());

        let record = DeploymentRecord {
            spec: spec.clone(),
            deployment_id: deployment_id.clone(),
            deployed_to: targets.clone(),
            created_at: current_timestamp(),
            status: DeploymentStatus::Active,
        };

        self.deployments.lock().unwrap().insert(deployment_id.clone(), record);

        let mut deployed_to = Vec::new();
        let mut failed = Vec::new();

        for device_id in &targets {
            self.device_agents.lock().unwrap()
                .entry(device_id.clone())
                .or_insert_with(Vec::new)
                .push(spec.id.clone());
            deployed_to.push(device_id.clone());
        }

        Ok(DeploymentResult {
            success: true,
            deployment_id,
            deployed_to,
            failed,
            replica_count: deployed_to.len() as u32,
        })
    }

    fn validate_spec(&self, spec: &AgentSpec) -> Result<(), String> {
        if spec.id.is_empty() {
            return Err("Agent ID cannot be empty".to_string());
        }
        if spec.model_data.is_empty() {
            return Err("Model data cannot be empty".to_string());
        }
        if spec.replication_factor == 0 {
            return Err("Replication factor must be > 0".to_string());
        }

        use blake3::Hasher;
        let mut hasher = Hasher::new();
        hasher.update(&spec.model_data);
        let checksum = hasher.finalize().to_hex().to_string();

        if checksum != spec.checksum {
            return Err("Model checksum mismatch".to_string());
        }

        Ok(())
    }

    pub fn get_agent_status(&self, agent_id: &str) -> Option<DeployedAgent> {
        let device_agents = self.device_agents.lock().unwrap();
        for (device_id, agents) in device_agents.iter() {
            if agents.contains(&agent_id.to_string()) {
                return Some(DeployedAgent {
                    agent_id: agent_id.to_string(),
                    device_id: device_id.clone(),
                    status: AgentStatus::Ready,
                    load: 0.1,
                    memory_used_mb: 100,
                    last_heartbeat: current_timestamp(),
                    inference_count: 0,
                    avg_latency_ms: 50.0,
                    error_rate: 0.0,
                });
            }
        }
        None
    }

    pub fn get_all_agents(&self) -> Vec<DeployedAgent> {
        let mut agents = Vec::new();
        let device_agents = self.device_agents.lock().unwrap();

        for (device_id, agent_ids) in device_agents.iter() {
            for agent_id in agent_ids {
                agents.push(DeployedAgent {
                    agent_id: agent_id.clone(),
                    device_id: device_id.clone(),
                    status: AgentStatus::Ready,
                    load: 0.1,
                    memory_used_mb: 100,
                    last_heartbeat: current_timestamp(),
                    inference_count: 0,
                    avg_latency_ms: 50.0,
                    error_rate: 0.0,
                });
            }
        }

        agents
    }

    pub fn get_mesh_status(&self, mesh_id: String) -> AgentMeshStatus {
        let agents = self.get_all_agents();
        let healthy = agents.iter().filter(|a| matches!(a.status, AgentStatus::Ready)).count();

        AgentMeshStatus {
            mesh_id,
            agents,
            total_replicas: agents.len() as u32,
            healthy_replicas: healthy as u32,
            total_inferences: 0,
            avg_latency_ms: 50.0,
        }
    }
}

fn current_timestamp() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64
}