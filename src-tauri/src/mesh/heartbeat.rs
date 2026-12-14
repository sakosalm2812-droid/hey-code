// src-tauri/src/mesh/heartbeat.rs
// Device health monitoring and heartbeat protocol

use std::time::{SystemTime, UNIX_EPOCH, Duration};
use std::sync::{Arc, Mutex};
use serde::{Serialize, Deserialize};
use std::collections::HashMap;
use tokio::sync::broadcast;
use tokio::time::interval;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Heartbeat {
    pub device_id: String,
    pub timestamp: u64,
    pub sequence: u64,
    pub health: HealthMetrics,
    pub status: DeviceStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthMetrics {
    pub cpu_usage_percent: f32,
    pub memory_usage_percent: f32,
    pub gpu_usage_percent: Option<f32>,
    pub gpu_memory_usage_percent: Option<f32>,
    pub temperature_celsius: Option<f32>,
    pub battery_percent: Option<u8>,
    pub network_latency_ms: u32,
    pub network_bandwidth_mbps: u32,
    pub disk_usage_percent: f32,
    pub uptime_seconds: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum DeviceStatus {
    Healthy,
    Degraded,
    Critical,
    Offline,
    Maintenance,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HeartbeatConfig {
    pub interval_ms: u64,
    pub missed_threshold: u32,
    pub degraded_thresholds: DegradedThresholds,
    pub critical_thresholds: CriticalThresholds,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DegradedThresholds {
    pub cpu_usage_percent: f32,
    pub memory_usage_percent: f32,
    pub temperature_celsius: f32,
    pub battery_percent: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CriticalThresholds {
    pub cpu_usage_percent: f32,
    pub memory_usage_percent: f32,
    pub temperature_celsius: f32,
    pub battery_percent: u8,
}

impl Default for HeartbeatConfig {
    fn default() -> Self {
        Self {
            interval_ms: 5000,
            missed_threshold: 3,
            degraded_thresholds: DegradedThresholds {
                cpu_usage_percent: 70.0,
                memory_usage_percent: 80.0,
                temperature_celsius: 75.0,
                battery_percent: 20,
            },
            critical_thresholds: CriticalThresholds {
                cpu_usage_percent: 90.0,
                memory_usage_percent: 95.0,
                temperature_celsius: 85.0,
                battery_percent: 5,
            },
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceHeartbeatState {
    pub device_id: String,
    pub last_heartbeat: Option<Heartbeat>,
    pub missed_count: u32,
    pub status: DeviceStatus,
    pub history: Vec<Heartbeat>,
}

pub struct HeartbeatManager {
    config: HeartbeatConfig,
    devices: Arc<Mutex<HashMap<String, DeviceHeartbeatState>>>,
    tx: broadcast::Sender<HeartbeatEvent>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum HeartbeatEvent {
    HeartbeatReceived(Heartbeat),
    DeviceStatusChanged(String, DeviceStatus, DeviceStatus),
    DeviceOffline(String),
    DeviceOnline(String),
}

impl HeartbeatManager {
    pub fn new(config: HeartbeatConfig) -> Self {
        let (tx, _) = broadcast::channel(1000);
        Self {
            config,
            devices: Arc::new(Mutex::new(HashMap::new())),
            tx,
        }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<HeartbeatEvent> {
        self.tx.subscribe()
    }

    pub fn receive_heartbeat(&self, heartbeat: Heartbeat) -> Result<(), String> {
        let mut devices = self.devices.lock().unwrap();
        let device_id = heartbeat.device_id.clone();

        let state = devices.entry(device_id.clone()).or_insert_with(|| DeviceHeartbeatState {
            device_id: device_id.clone(),
            last_heartbeat: None,
            missed_count: 0,
            status: DeviceStatus::Healthy,
            history: Vec::new(),
        });

        let old_status = state.status.clone();
        state.last_heartbeat = Some(heartbeat.clone());
        state.missed_count = 0;

        if let Some(ref hb) = state.last_heartbeat {
            state.status = self.evaluate_health(&hb.health);
        }

        state.history.push(heartbeat.clone());
        if state.history.len() > 100 {
            state.history.remove(0);
        }

        if state.status != old_status {
            let _ = self.tx.send(HeartbeatEvent::DeviceStatusChanged(
                device_id.clone(),
                old_status,
                state.status.clone(),
            ));
        }

        let _ = self.tx.send(HeartbeatEvent::HeartbeatReceived(heartbeat));

        Ok(())
    }

    fn evaluate_health(&self, health: &HealthMetrics) -> DeviceStatus {
        if health.cpu_usage_percent > self.config.critical_thresholds.cpu_usage_percent ||
           health.memory_usage_percent > self.config.critical_thresholds.memory_usage_percent ||
           health.temperature_celsius.unwrap_or(0.0) > self.config.critical_thresholds.temperature_celsius ||
           health.battery_percent.unwrap_or(100) < self.config.critical_thresholds.battery_percent {
            return DeviceStatus::Critical;
        }

        if health.cpu_usage_percent > self.config.degraded_thresholds.cpu_usage_percent ||
           health.memory_usage_percent > self.config.degraded_thresholds.memory_usage_percent ||
           health.temperature_celsius.unwrap_or(0.0) > self.config.degraded_thresholds.temperature_celsius ||
           health.battery_percent.unwrap_or(100) < self.config.degraded_thresholds.battery_percent {
            return DeviceStatus::Degraded;
        }

        DeviceStatus::Healthy
    }

    pub async fn check_missed_heartbeats(&self) {
        let mut devices = self.devices.lock().unwrap();
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as u64;
        let timeout_ms = self.config.interval_ms * self.config.missed_threshold as u64;

        for (device_id, state) in devices.iter_mut() {
            if let Some(ref last_hb) = state.last_heartbeat {
                if now - last_hb.timestamp > timeout_ms {
                    state.missed_count += 1;
                    if state.missed_count >= self.config.missed_threshold {
                        if state.status != DeviceStatus::Offline {
                            let _ = self.tx.send(HeartbeatEvent::DeviceOffline(device_id.clone()));
                            state.status = DeviceStatus::Offline;
                        }
                    }
                }
            }
        }
    }

    pub fn get_device_status(&self, device_id: &str) -> Option<DeviceStatus> {
        self.devices.lock().unwrap()
            .get(device_id)
            .map(|s| s.status.clone())
    }

    pub fn get_device_health(&self, device_id: &str) -> Option<HealthMetrics> {
        self.devices.lock().unwrap()
            .get(device_id)
            .and_then(|s| s.last_heartbeat.as_ref())
            .map(|h| h.health.clone())
    }

    pub fn get_all_devices(&self) -> Vec<DeviceHeartbeatState> {
        self.devices.lock().unwrap().values().cloned().collect()
    }

    pub fn start_monitor(&self) {
        let manager = self.clone();
        tokio::spawn(async move {
            let mut interval = interval(Duration::from_millis(manager.config.interval_ms));
            loop {
                interval.tick().await;
                manager.check_missed_heartbeats().await;
            }
        });
    }
}

impl Clone for HeartbeatManager {
    fn clone(&self) -> Self {
        Self {
            config: self.config.clone(),
            devices: self.devices.clone(),
            tx: self.tx.clone(),
        }
    }
}