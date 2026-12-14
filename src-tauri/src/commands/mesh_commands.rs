// src-tauri/src/commands/mesh_commands.rs
// Tauri commands for Cross-Device Mesh operations

use crate::mesh::{MeshManager, MeshConfig, EncryptionType, MeshState, Device, DeviceType, Platform, DeviceCapabilities, GpuInfo, NetworkInfo, DeviceStatus, MeshRole};
use tauri::{State, command};
use std::sync::{Arc, Mutex};
use uuid::Uuid;
use sysinfo::System;
use num_cpus;

#[command]
pub async fn mesh_join(
    mesh_state: State<'_, MeshState>,
    device_name: String,
    device_type: String,
    platform: String,
    invitation_code: Option<String>,
) -> Result<String, String> {
    let mesh_manager = mesh_state.mesh_manager.lock().unwrap();
    let mut manager = mesh_manager.clone();
    drop(mesh_manager);

    let device = Device {
        id: format!("hey-{}", Uuid::new_v4()),
        name: device_name,
        device_type: match device_type.as_str() {
            "Desktop" => DeviceType::Desktop,
            "Laptop" => DeviceType::Laptop,
            "Phone" => DeviceType::Phone,
            "Tablet" => DeviceType::Tablet,
            "Watch" => DeviceType::Watch,
            "Headset" => DeviceType::Headset,
            "TV" => DeviceType::TV,
            "Server" => DeviceType::Server,
            _ => DeviceType::Desktop,
        },
        platform: match platform.as_str() {
            "Windows" => Platform::Windows,
            "MacOS" => Platform::MacOS,
            "Linux" => Platform::Linux,
            "iOS" => Platform::iOS,
            "Android" => Platform::Android,
            "VisionOS" => Platform::VisionOS,
            _ => Platform::Windows,
        },
        capabilities: DeviceCapabilities {
            cpu_cores: num_cpus::get() as u32,
            gpu: None,
            memory_gb: System::new_all().total_memory() / (1024 * 1024 * 1024),
            storage_gb: 0,
            battery_percent: None,
            network: NetworkInfo {
                bandwidth_mbps: 1000,
                latency_ms: 10,
                connection_type: "ethernet".to_string(),
            },
            sensors: vec![],
            compute_score: 1.0,
        },
        status: DeviceStatus {
            online: true,
            active: true,
            current_load: 0.0,
            available_for_offload: true,
            mesh_role: MeshRole::Worker,
            health_status: "healthy".to_string(),
        },
        last_seen: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64,
        owner_id: "local".to_string(),
    };

    manager.join_mesh(device, invitation_code).await
}

#[command]
pub async fn mesh_get_status(
    mesh_state: State<'_, MeshState>,
) -> Result<crate::mesh::MeshStatus, String> {
    let mesh_manager = mesh_state.mesh_manager.lock().unwrap();
    Ok(mesh_manager.get_mesh_status())
}

#[command]
pub async fn mesh_leave(
    mesh_state: State<'_, MeshState>,
    device_id: String,
) -> Result<(), String> {
    let mesh_manager = mesh_state.mesh_manager.lock().unwrap();
    mesh_manager.remove_device(&device_id);
    Ok(())
}

#[command]
pub async fn clipboard_sync(
    mesh_state: State<'_, MeshState>,
    content: String,
    source_device: String,
) -> Result<Vec<String>, String> {
    let mesh_manager = mesh_state.mesh_manager.lock().unwrap();
    mesh_manager.sync_clipboard(content, &source_device).await
}

#[command]
pub async fn clipboard_get(
    mesh_state: State<'_, MeshState>,
) -> Result<String, String> {
    let mesh_manager = mesh_state.mesh_manager.lock().unwrap();
    let devices = mesh_manager.get_devices();
    if let Some(device) = devices.first() {
        let crdt = &mesh_manager.crdt;
        let mut txn = crdt.doc.transact();
        let clipboard = txn.get_map("clipboard");
        if let Some(entry) = clipboard.get::<_, serde_json::Value>(&txn, "current") {
            if let Ok(content) = entry.get("content").and_then(|v| v.as_str()) {
                return Ok(content.to_string());
            }
        }
    }
    Ok(String::new())
}

#[command]
pub async fn compute_offload(
    mesh_state: State<'_, MeshState>,
    task_type: String,
    payload: serde_json::Value,
    requirements: crate::mesh::gpu_pool::ComputeRequirements,
    hcu_budget: u64,
) -> Result<crate::mesh::gpu_pool::ComputeResponse, String> {
    let mesh_manager = mesh_state.mesh_manager.lock().unwrap();

    let request = crate::mesh::gpu_pool::ComputeRequest {
        task_id: format!("task-{}", Uuid::new_v4()),
        task_type: match task_type.as_str() {
            "Inference" => crate::mesh::gpu_pool::TaskType::Inference,
            "Training" => crate::mesh::gpu_pool::TaskType::Training,
            "Rendering" => crate::mesh::gpu_pool::TaskType::Rendering,
            "Computation" => crate::mesh::gpu_pool::TaskType::Computation,
            "Embedding" => crate::mesh::gpu_pool::TaskType::Embedding,
            "Quantization" => crate::mesh::gpu_pool::TaskType::Quantization,
            _ => crate::mesh::gpu_pool::TaskType::Computation,
        },
        payload,
        requirements,
        prefer_local: true,
        hcu_budget,
        timeout_ms: 30000,
    };

    let estimated_hcu = mesh_manager.gpu_pool.estimate_hcu(&request);
    if estimated_hcu > request.hcu_budget {
        return Ok(crate::mesh::gpu_pool::ComputeResponse {
            success: false,
            result: None,
            latency_ms: 0,
            hcu_used: 0,
            error: Some("HCU budget exceeded".to_string()),
            device_id: "".to_string(),
        });
    }

    match mesh_manager.gpu_pool.find_best_device(&request.requirements) {
        Ok(device) => {
            // Simulate compute offload
            Ok(crate::mesh::gpu_pool::ComputeResponse {
                success: true,
                result: Some(serde_json::json!({"status": "completed"})),
                latency_ms: 50,
                hcu_used: estimated_hcu,
                error: None,
                device_id: device.id,
            })
        }
        Err(e) => Ok(crate::mesh::gpu_pool::ComputeResponse {
            success: false,
            result: None,
            latency_ms: 0,
            hcu_used: 0,
            error: Some(e),
            device_id: "".to_string(),
        }),
    }
}

#[command]
pub async fn compute_session_status(
    mesh_state: State<'_, MeshState>,
) -> Result<Vec<crate::mesh::gpu_pool::GpuDevice>, String> {
    let mesh_manager = mesh_state.mesh_manager.lock().unwrap();
    let devices = mesh_manager.gpu_pool.devices.lock().unwrap();
    Ok(devices.values().cloned().collect())
}

#[command]
pub async fn spatial_update_position(
    mesh_state: State<'_, MeshState>,
    x: f64,
    y: f64,
    z: f64,
    accuracy_cm: f64,
    anchor_distances: std::collections::HashMap<String, f64>,
) -> Result<Vec<crate::mesh::uwb::NearbyDevice>, String> {
    let mesh_manager = mesh_state.mesh_manager.lock().unwrap();
    let position = crate::mesh::uwb::SpatialPosition {
        x,
        y,
        z,
        accuracy_cm,
        timestamp: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64,
        anchor_distances,
    };
    mesh_manager.update_spatial_position(position).await
}

#[command]
pub async fn ghost_cursor_update(
    mesh_state: State<'_, MeshState>,
    device_id: String,
    x: f64,
    y: f64,
    z: f64,
) -> Result<(), String> {
    let mesh_manager = mesh_state.mesh_manager.lock().unwrap();
    let position = crate::mesh::uwb::SpatialPosition {
        x,
        y,
        z,
        accuracy_cm: 1.0,
        timestamp: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64,
        anchor_distances: std::collections::HashMap::new(),
    };
    mesh_manager.uwb_manager.update_position(position).await?;
    Ok(())
}

#[command]
pub async fn agent_deploy(
    mesh_state: State<'_, MeshState>,
    agent_id: String,
    name: String,
    category: String,
    model_data: Vec<u8>,
    config: serde_json::Value,
    replication_factor: u32,
    targets: Vec<String>,
) -> Result<crate::mesh::agent_mesh::DeploymentResult, String> {
    let mesh_manager = mesh_state.mesh_manager.lock().unwrap();

    use blake3::Hasher;
    let mut hasher = Hasher::new();
    hasher.update(&model_data);
    let checksum = hasher.finalize().to_hex().to_string();

    let spec = crate::mesh::agent_mesh::AgentSpec {
        id: agent_id,
        name,
        category,
        model_data,
        config,
        required_compute: crate::mesh::gpu_pool::ComputeRequirements {
            min_compute_score: 1.0,
            gpu_required: false,
            vram_min_gb: None,
            max_latency_ms: 1000,
            required_capabilities: vec![],
        },
        replication_factor,
        version: "1.0.0".to_string(),
        checksum,
    };

    mesh_manager.deploy_agent(spec, targets).await
}

#[command]
pub async fn agent_mesh_status(
    mesh_state: State<'_, MeshState>,
) -> Result<crate::mesh::agent_mesh::AgentMeshStatus, String> {
    let mesh_manager = mesh_state.mesh_manager.lock().unwrap();
    Ok(mesh_manager.agent_mesh.get_mesh_status(mesh_manager.config.mesh_id.clone()))
}

#[command]
pub async fn crdt_sync(
    mesh_state: State<'_, MeshState>,
    update: Vec<u8>,
) -> Result<Vec<u8>, String> {
    let mesh_manager = mesh_state.mesh_manager.lock().unwrap();
    let state_vector = mesh_manager.crdt.get_state_vector();
    mesh_manager.crdt.apply_update(&update)?;
    Ok(mesh_manager.crdt.encode_update(&state_vector))
}

#[command]
pub async fn mesh_security_status(
    mesh_state: State<'_, MeshState>,
) -> Result<serde_json::Value, String> {
    let mesh_manager = mesh_state.mesh_manager.lock().unwrap();
    let tpm_device = mesh_manager.tpm.get_device(&mesh_manager.config.mesh_id);
    let attestation_identities: Vec<_> = mesh_manager.attestation.identities.lock().unwrap().values().cloned().collect();

    Ok(serde_json::json!({
        "encryption": "Noise_XX_25519_ChaChaPoly_BLAKE2s",
        "tpm_registered": tpm_device.is_some(),
        "attestation_identities": attestation_identities.len(),
        "noise_sessions": mesh_manager.noise_manager.sessions.lock().unwrap().len(),
        "webrtc_sessions": mesh_manager.active_sessions(),
    }))
}

#[command]
pub async fn mesh_create_invitation(
    mesh_state: State<'_, MeshState>,
    expires_in_hours: Option<u64>,
) -> Result<String, String> {
    let mesh_manager = mesh_state.mesh_manager.lock().unwrap();
    let expiration = expires_in_hours.unwrap_or(24);
    let invitation = format!(
        "HEY-{}-{}",
        mesh_manager.config.mesh_id,
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64 + (expiration * 3600 * 1000)
    );
    Ok(invitation)
}

#[command]
pub async fn mesh_revoke_device(
    mesh_state: State<'_, MeshState>,
    device_id: String,
) -> Result<(), String> {
    let mesh_manager = mesh_state.mesh_manager.lock().unwrap();
    mesh_manager.remove_device(&device_id);
    mesh_manager.noise_manager.sessions.lock().unwrap().remove(&device_id);
    Ok(())
}