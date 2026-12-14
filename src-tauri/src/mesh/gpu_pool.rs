// src-tauri/src/mesh/gpu_pool.rs
// GPU Pooling for compute fusion across mesh devices

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComputeRequest {
    pub task_id: String,
    pub task_type: TaskType,
    pub payload: serde_json::Value,
    pub requirements: ComputeRequirements,
    pub prefer_local: bool,
    pub hcu_budget: u64,
    pub timeout_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum TaskType {
    Inference,
    Training,
    Rendering,
    Computation,
    Embedding,
    Quantization,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComputeRequirements {
    pub min_compute_score: f64,
    pub gpu_required: bool,
    pub vram_min_gb: Option<u32>,
    pub max_latency_ms: u64,
    pub required_capabilities: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComputeResponse {
    pub success: bool,
    pub result: Option<serde_json::Value>,
    pub latency_ms: u64,
    pub hcu_used: u64,
    pub error: Option<String>,
    pub device_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GpuDevice {
    pub id: String,
    pub name: String,
    pub device_type: String,
    pub compute_capability: f64,
    pub vram_gb: u32,
    pub vram_available_gb: u32,
    pub utilization: f64,
    pub memory_utilization: f64,
    pub temperature_c: u32,
    pub power_watts: u32,
    pub supported_precisions: Vec<String>,
    pub driver_version: String,
    pub cuda_version: Option<String>,
    pub rocm_version: Option<String>,
}

pub struct GpuPool {
    devices: Arc<Mutex<HashMap<String, GpuDevice>>>,
    local_devices: Arc<Mutex<Vec<String>>>,
}

impl GpuPool {
    pub fn new() -> Self {
        Self {
            devices: Arc::new(Mutex::new(HashMap::new())),
            local_devices: Arc::new(Mutex::new(Vec::new())),
        }
    }

    pub fn register_device(&self, device: GpuDevice) -> Result<(), String> {
        let mut devices = self.devices.lock().unwrap();
        if device.vram_gb == 0 && device.compute_capability == 0.0 {
            return Err("Invalid GPU device".to_string());
        }
        devices.insert(device.id.clone(), device);
        Ok(())
    }

    pub fn unregister_device(&self, device_id: &str) -> Result<(), String> {
        let mut devices = self.devices.lock().unwrap();
        devices.remove(device_id);
        Ok(())
    }

    pub fn update_device_status(&self, device_id: &str, utilization: f64, memory_utilization: f64, vram_available_gb: u32, temperature_c: u32) -> Result<(), String> {
        let mut devices = self.devices.lock().unwrap();
        if let Some(device) = devices.get_mut(device_id) {
            device.utilization = utilization;
            device.memory_utilization = memory_utilization;
            device.vram_available_gb = vram_available_gb;
            device.temperature_c = temperature_c;
            Ok(())
        } else {
            Err("Device not found".to_string())
        }
    }

    pub fn find_best_device(&self, requirements: &ComputeRequirements) -> Result<GpuDevice, String> {
        let devices = self.devices.lock().unwrap();

        let mut candidates: Vec<&GpuDevice> = devices.values()
            .filter(|d| {
                if d.compute_capability < requirements.min_compute_score {
                    return false;
                }
                if requirements.gpu_required && d.vram_gb == 0 {
                    return false;
                }
                if let Some(vram_min) = requirements.vram_min_gb {
                    if d.vram_available_gb < vram_min {
                        return false;
                    }
                }
                for cap in &requirements.required_capabilities {
                    if !d.supported_precisions.contains(cap) {
                        return false;
                    }
                }
                true
            })
            .collect();

        if candidates.is_empty() {
            return Err("No suitable device found".to_string());
        }

        let local = self.local_devices.lock().unwrap();
        candidates.sort_by(|a, b| {
            let a_local = local.contains(&a.id);
            let b_local = local.contains(&b.id);
            match (a_local, b_local) {
                (true, false) => std::cmp::Ordering::Less,
                (false, true) => std::cmp::Ordering::Greater,
                _ => a.utilization.partial_cmp(&b.utilization).unwrap()
            }
        });

        Ok(candidates[0].clone())
    }

    pub fn estimate_hcu(&self, request: &ComputeRequest) -> u64 {
        let base = match request.task_type {
            TaskType::Inference => 500,
            TaskType::Training => 5000,
            TaskType::Rendering => 2000,
            TaskType::Computation => 1000,
            TaskType::Embedding => 200,
            TaskType::Quantization => 3000,
        };

        let gpu_multiplier = if request.requirements.gpu_required { 2 } else { 1 };
        let vram_multiplier = request.requirements.vram_min_gb.unwrap_or(1) as u64;

        base * gpu_multiplier * vram_multiplier.max(1)
    }
}