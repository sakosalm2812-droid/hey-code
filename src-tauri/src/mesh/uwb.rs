// src-tauri/src/mesh/uwb.rs
// UWB (Ultra-Wideband) positioning for spatial awareness and ghost cursor

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UwbConfig {
    pub update_interval_ms: u64,
    pub max_range_m: f64,
    pub accuracy_cm: f64,
    pub anchor_ids: Vec<String>,
    pub enable_ghost_cursor: bool,
    pub cursor_smoothing: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpatialPosition {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub accuracy_cm: f64,
    pub timestamp: u64,
    pub anchor_distances: HashMap<String, f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UwbAnchor {
    pub id: String,
    pub position: SpatialPosition,
    pub calibrated: bool,
    pub last_seen: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NearbyDevice {
    pub device_id: String,
    pub distance_cm: f64,
    pub relative_position: SpatialPosition,
    pub angle_azimuth: f64,
    pub angle_elevation: f64,
    pub signal_strength: f64,
    pub capabilities: crate::mesh::DeviceCapabilities,
    pub last_update: u64,
}

pub struct UwbManager {
    config: UwbConfig,
    local_position: Arc<Mutex<Option<SpatialPosition>>>,
    anchors: Arc<Mutex<HashMap<String, UwbAnchor>>>,
    nearby_devices: Arc<Mutex<HashMap<String, NearbyDevice>>>,
}

impl UwbManager {
    pub fn new() -> Self {
        Self {
            config: UwbConfig::default(),
            local_position: Arc::new(Mutex::new(None)),
            anchors: Arc::new(Mutex::new(HashMap::new())),
            nearby_devices: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub async fn update_position(&self, position: SpatialPosition) -> Result<Vec<NearbyDevice>, String> {
        let mut local_pos = self.local_position.lock().unwrap();
        *local_pos = Some(position.clone());

        if !position.anchor_distances.is_empty() {
            let mut anchors = self.anchors.lock().unwrap();
            for (anchor_id, distance) in position.anchor_distances {
                anchors.entry(anchor_id.clone()).or_insert_with(|| UwbAnchor {
                    id: anchor_id.clone(),
                    position: SpatialPosition {
                        x: 0.0, y: 0.0, z: 0.0,
                        accuracy_cm: 0.0,
                        timestamp: current_timestamp(),
                        anchor_distances: HashMap::new(),
                    },
                    calibrated: true,
                    last_seen: current_timestamp(),
                });
            }
        }

        let nearby = self.calculate_nearby_devices().await?;
        Ok(nearby)
    }

    async fn calculate_nearby_devices(&self) -> Result<Vec<NearbyDevice>, String> {
        let mut devices = Vec::new();

        let anchors = self.anchors.lock().unwrap();
        for (anchor_id, anchor) in anchors.iter() {
            devices.push(NearbyDevice {
                device_id: format!("anchor_{}", anchor_id),
                distance_cm: anchor.position.x * 100.0,
                relative_position: anchor.position.clone(),
                angle_azimuth: 0.0,
                angle_elevation: 0.0,
                signal_strength: -50.0,
                capabilities: crate::mesh::DeviceCapabilities::default(),
                last_update: anchor.last_seen,
            });
        }

        Ok(devices)
    }

    pub fn calibrate_anchor(&self, anchor_id: String, position: SpatialPosition) -> Result<(), String> {
        let mut anchors = self.anchors.lock().unwrap();
        anchors.insert(anchor_id, UwbAnchor {
            id: anchor_id,
            position,
            calibrated: true,
            last_seen: current_timestamp(),
        });
        Ok(())
    }

    pub fn get_local_position(&self) -> Option<SpatialPosition> {
        self.local_position.lock().unwrap().clone()
    }
}

impl Default for UwbConfig {
    fn default() -> Self {
        Self {
            update_interval_ms: 100,
            max_range_m: 30.0,
            accuracy_cm: 10.0,
            anchor_ids: Vec::new(),
            enable_ghost_cursor: true,
            cursor_smoothing: 0.3,
        }
    }
}

fn current_timestamp() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64
}