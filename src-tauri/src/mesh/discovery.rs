// src-tauri/src/mesh/discovery.rs
// mDNS/Bonjour discovery for local mesh formation

use std::time::{Duration, SystemTime, UNIX_EPOCH};
use std::sync::{Arc, Mutex};
use serde::{Serialize, Deserialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceInfo {
    pub device_id: String,
    pub device_name: String,
    pub device_type: String,
    pub network: NetworkInfo,
    pub last_seen: u64,
    pub capabilities: DeviceCapabilities,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceCapabilities {
    pub compute_score: f64,
    pub gpu_vram_mb: Option<u32>,
    pub memory_gb: u32,
    pub available_for_offload: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkInfo {
    pub local_ip: String,
    pub port: u16,
    pub bandwidth_mbps: u32,
    pub latency_ms: u32,
}

pub struct MdnsDiscovery {
    pub service_type: String,
    pub instance_name: String,
    pub ttl_seconds: u32,
    pub port: u16,
    discovered_devices: Arc<Mutex<HashMap<String, DeviceInfo>>>,
}

impl MdnsDiscovery {
    pub fn new(instance_name: String, port: u16) -> Self {
        Self {
            service_type: "_hey-mesh._tcp".to_string(),
            instance_name,
            ttl_seconds: 120,
            port,
            discovered_devices: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub async fn start_browsing(&self) -> Result<(), String> {
        Ok(())
    }

    pub async fn start_advertising(&self) -> Result<(), String> {
        Ok(())
    }

    pub fn add_discovered_device(&self, device: DeviceInfo) {
        let mut devices = self.discovered_devices.lock().unwrap();
        devices.insert(device.device_id.clone(), device);
    }

    pub fn remove_discovered_device(&self, device_id: &str) {
        let mut devices = self.discovered_devices.lock().unwrap();
        devices.remove(device_id);
    }

    pub fn update_device_timestamp(&self, device_id: &str) {
        let mut devices = self.discovered_devices.lock().unwrap();
        if let Some(device) = devices.get_mut(device_id) {
            device.last_seen = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_millis() as u64;
        }
    }

    pub fn get_discovered_devices(&self, age_threshold_ms: u64) -> Vec<DeviceInfo> {
        let devices = self.discovered_devices.lock().unwrap();
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64;

        devices.values()
            .filter(|d| (now - d.last_seen) < age_threshold_ms)
            .cloned()
            .collect()
    }

    pub fn cleanup_stale_devices(&self, stale_threshold_ms: u64) {
        let mut devices = self.discovered_devices.lock().unwrap();
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64;

        devices.retain(|_, d| (now - d.last_seen) < stale_threshold_ms);
    }
}