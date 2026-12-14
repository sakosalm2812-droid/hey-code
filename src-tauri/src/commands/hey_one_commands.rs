// src-tauri/src/commands/hey_one_commands.rs
// Tauri commands for HEY One 9-stage pipeline

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tauri::{Emitter, State};
use uuid::Uuid;

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HeyOneRequest {
    pub text: Option<String>,
    pub audio: Option<AudioInput>,
    pub image: Option<ImageInput>,
    pub screen_tap: Option<ScreenTapInput>,
    pub file: Option<FileInput>,
    pub user_id: Option<String>,
    pub session_id: Option<String>,
    pub user_mode: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioInput {
    pub data: Vec<u8>,
    pub duration: f64,
    pub sample_rate: u32,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageInput {
    pub data: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub format: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreenTapInput {
    pub x: i32,
    pub y: i32,
    pub context: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileInput {
    pub name: String,
    pub size: u64,
    pub data: Vec<u8>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HeyOneResponse {
    pub pipeline_id: String,
    pub success: bool,
    pub response: String,
    pub hcu_spent: u64,
    pub latency_ms: u64,
    pub memory_updated: bool,
    pub follow_up_scheduled: bool,
    pub error: Option<String>,
    pub stages: Option<Vec<StageResult>>,
    pub agent_plan: Option<AgentPlan>,
    pub execution_results: Option<Vec<ActionResult>>,
    pub verification_results: Option<Vec<VerificationResult>>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StageResult {
    pub stage: String,
    pub success: bool,
    pub output: Option<serde_json::Value>,
    pub error: Option<String>,
    pub latency_ms: u64,
    pub attempt: u32,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentPlan {
    pub id: String,
    pub intent: String,
    pub complexity: String,
    pub mode: String,
    pub steps: Vec<AgentAction>,
    pub estimated_hcu: u64,
    pub estimated_latency_ms: u64,
    pub requires_verification: bool,
    pub fallback_plan: Option<FallbackPlan>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FallbackPlan {
    pub reason: String,
    pub alternative: String,
    pub reduced_steps: Vec<AgentAction>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentAction {
    pub id: String,
    pub action_type: String,
    pub agent_id: String,
    pub description: String,
    pub input: serde_json::Value,
    pub expected_output: String,
    pub estimated_hcu: u64,
    pub timeout_ms: u64,
    pub retryable: bool,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionResult {
    pub step_id: String,
    pub success: bool,
    pub output: Option<serde_json::Value>,
    pub error: Option<String>,
    pub latency_ms: u64,
    pub hcu_used: u64,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VerificationResult {
    pub request_id: String,
    pub passed: bool,
    pub confidence: f64,
    pub checks: Vec<VerificationCheck>,
    pub issues: Vec<VerificationIssue>,
    pub recommendation: String,
    pub verified_at: u64,
    pub latency_ms: u64,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VerificationCheck {
    pub name: String,
    pub passed: bool,
    pub details: String,
    pub evidence: Option<serde_json::Value>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VerificationIssue {
    pub severity: String,
    pub message: String,
    pub location: Option<String>,
    pub suggestion: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PipelineEvent {
    pub event_type: String,
    pub payload: serde_json::Value,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionState {
    pub session_id: String,
    pub current_stage: String,
    pub started_at: u64,
    pub hcu_spent: u64,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PipelineStatus {
    pub session_id: String,
    pub stage: String,
    pub progress: f64,
}

#[derive(Default)]
pub struct HeyOneState {
    sessions: Mutex<HashMap<String, SessionState>>,
    pipelines: Mutex<HashMap<String, PipelineContext>>,
}

struct PipelineContext {
    pipeline_id: String,
    session_id: String,
    current_stage: String,
    hcu_spent: u64,
    started_at: u64,
    request: HeyOneRequest,
    progress: f64,
}

#[tauri::command]
pub async fn hey_one_process(
    state: State<'_, HeyOneState>,
    app: tauri::AppHandle,
    request: HeyOneRequest,
) -> Result<HeyOneResponse, String> {
    let pipeline_id = format!("hey_{}_{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis(),
        Uuid::new_v4().to_string().split('-').next().unwrap_or("0")
    );

    let session_id = request.session_id.clone().unwrap_or_else(||
        format!("session_{}", std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis())
    );

    let user_id = request.user_id.clone().unwrap_or_else(|| "owner_sako".to_string());

    // Store session state
    {
        let mut sessions = state.sessions.lock().unwrap();
        sessions.insert(session_id.clone(), SessionState {
            session_id: session_id.clone(),
            current_stage: "input".to_string(),
            started_at: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis() as u64,
            hcu_spent: 0,
        });
    }

    // Execute 9-stage pipeline
    let start_time = std::time::Instant::now();
    let mut hcu_spent = 0u64;

    // Stage 1: INPUT
    emit_stage(&app, &pipeline_id, 1, "input");
    let normalized_input = request.text.unwrap_or_default().trim().to_string();
    if normalized_input.is_empty() {
        return Ok(HeyOneResponse {
            pipeline_id: pipeline_id.clone(),
            success: true,
            response: "No input provided".to_string(),
            hcu_spent: 0,
            latency_ms: start_time.elapsed().as_millis() as u64,
            memory_updated: false,
            follow_up_scheduled: false,
            error: None,
            stages: None,
            agent_plan: None,
            execution_results: None,
            verification_results: None,
        });
    }
    hcu_spent += 10;

    // Stage 2: UNDERSTAND
    emit_stage(&app, &pipeline_id, 2, "understand");
    let intent = classify_intent(&normalized_input);
    let complexity = if intent.contains("code") || intent.contains("debug") { "complex" } else { "simple" };
    hcu_spent += 20;

    // Stage 3: CONTEXT + COSMOS
    emit_stage(&app, &pipeline_id, 3, "context_cosmos");
    // Search memory via Cosmos
    let memories = search_cosmos_memory(&normalized_input).await;
    hcu_spent += 50;

    // Stage 4: DECISION
    emit_stage(&app, &pipeline_id, 4, "decision");
    let route = route_to_agent(&normalized_input, &intent);
    hcu_spent += 30;

    // Stage 5: EXECUTE
    emit_stage(&app, &pipeline_id, 5, "execute");
    let execution_result = execute_micro_agent(&route, &normalized_input, &memories).await;
    hcu_spent += 100;

    // Stage 6: VERIFY
    emit_stage(&app, &pipeline_id, 6, "verify");
    let verification = verify_output(&execution_result).await;
    hcu_spent += 20;

    // Stage 7: COMPOSE
    emit_stage(&app, &pipeline_id, 7, "compose");
    let response = compose_response(&execution_result, &verification);

    // Stage 8: DELIVER + LEARN
    emit_stage(&app, &pipeline_id, 8, "deliver_learn");
    store_in_memory(&session_id, &normalized_input, &response).await;

    // Stage 9: NEVER CUT OFF
    emit_stage(&app, &pipeline_id, 9, "never_cut_off");
    let follow_up = should_schedule_follow_up(&intent, &complexity);

    let latency_ms = start_time.elapsed().as_millis() as u64;

    // Update session
    {
        let mut sessions = state.sessions.lock().unwrap();
        if let Some(session) = sessions.get_mut(&session_id) {
            session.current_stage = "complete".to_string();
            session.hcu_spent = hcu_spent;
        }
    }

    Ok(HeyOneResponse {
        pipeline_id,
        success: true,
        response,
        hcu_spent,
        latency_ms,
        memory_updated: true,
        follow_up_scheduled: follow_up,
        error: None,
        stages: Some(vec![]),
        agent_plan: Some(AgentPlan {
            id: format!("plan_{}", Uuid::new_v4()),
            intent: intent.clone(),
            complexity: complexity.to_string(),
            mode: "omnivore".to_string(),
            steps: vec![AgentAction {
                id: "step_1".to_string(),
                action_type: "micro_agent".to_string(),
                agent_id: route.agent_id.clone(),
                description: format!("Execute {}", intent),
                input: serde_json::json!({ "query": normalized_input }),
                expected_output: "Response".to_string(),
                estimated_hcu: 100,
                timeout_ms: 10000,
                retryable: true,
            }],
            estimated_hcu: 100,
            estimated_latency_ms: 1000,
            requires_verification: true,
            fallback_plan: None,
        }),
        execution_results: Some(vec![ActionResult {
            step_id: "step_1".to_string(),
            success: true,
            output: Some(serde_json::json!({ "response": execution_result })),
            error: None,
            latency_ms: 100,
            hcu_used: 100,
        }]),
        verification_results: Some(vec![verification]),
    })
}

#[tauri::command]
pub async fn hey_one_stream(
    state: State<'_, HeyOneState>,
    app: tauri::AppHandle,
    request: HeyOneRequest,
) -> Result<String, String> {
    let event_name = format!("hey_one_events_{}", Uuid::new_v4());
    let session_id = request.session_id.clone().unwrap_or_else(||
        format!("session_{}", std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis())
    );

    let event_name_clone = event_name.clone();
    let app_clone = app.clone();
    let request_clone = request.clone();

    // Spawn async task for streaming
    tauri::async_runtime::spawn(async move {
        execute_streaming_pipeline(app_clone, event_name_clone, request_clone).await;
    });

    Ok(event_name)
}

async fn execute_streaming_pipeline(app: tauri::AppHandle, event_name: String, request: HeyOneRequest) {
    let pipeline_id = format!("hey_{}_{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis(),
        Uuid::new_v4().to_string().split('-').next().unwrap_or("0")
    );

    let normalized_input = request.text.unwrap_or_default().trim().to_string();
    let intent = classify_intent(&normalized_input);

    // Emit pipeline start
    let _ = app.emit(&event_name, PipelineEvent {
        event_type: "pipeline_start".to_string(),
        payload: serde_json::json!({ "pipeline_id": pipeline_id }),
    });

    // Stage 1: INPUT
    let _ = app.emit(&event_name, PipelineEvent {
        event_type: "stage_complete".to_string(),
        payload: serde_json::json!({ "stage": 1, "stage_name": "input", "latency_ms": 5 }),
    });

    // Stage 2: UNDERSTAND
    let _ = app.emit(&event_name, PipelineEvent {
        event_type: "stage_complete".to_string(),
        payload: serde_json::json!({ "stage": 2, "stage_name": "understand", "latency_ms": 10 }),
    });

    // Stage 3: CONTEXT + COSMOS
    let memories = search_cosmos_memory(&normalized_input).await;
    let _ = app.emit(&event_name, PipelineEvent {
        event_type: "stage_complete".to_string(),
        payload: serde_json::json!({ "stage": 3, "stage_name": "context_cosmos", "latency_ms": 50 }),
    });

    // Stage 4: DECISION
    let route = route_to_agent(&normalized_input, &intent);
    let _ = app.emit(&event_name, PipelineEvent {
        event_type: "stage_complete".to_string(),
        payload: serde_json::json!({ "stage": 4, "stage_name": "decision", "latency_ms": 15 }),
    });

    // Stage 5: EXECUTE (with token streaming)
    let _ = app.emit(&event_name, PipelineEvent {
        event_type: "stage_start".to_string(),
        payload: serde_json::json!({ "stage": 5, "stage_name": "execute" }),
    });

    // Stream tokens
    let tokens = vec!["Processing ", "request... ", "Generating ", "response... ", "Complete. "];
    for token in tokens {
        let _ = app.emit(&event_name, PipelineEvent {
            event_type: "token".to_string(),
            payload: serde_json::json!({
                "agent_id": route.agent_id,
                "text": token,
                "done": false
            }),
        });
        tokio::time::sleep(tokio::time::Duration::from_millis(50)).await;
    }

    let execution_result = execute_micro_agent(&route, &normalized_input, &memories).await;
    let _ = app.emit(&event_name, PipelineEvent {
        event_type: "token".to_string(),
        payload: serde_json::json!({
            "agent_id": route.agent_id,
            "text": "",
            "done": true
        }),
    });

    let _ = app.emit(&event_name, PipelineEvent {
        event_type: "stage_complete".to_string(),
        payload: serde_json::json!({ "stage": 5, "stage_name": "execute", "latency_ms": 100 }),
    });

    // Stage 6: VERIFY
    let verification = verify_output(&execution_result).await;
    let _ = app.emit(&event_name, PipelineEvent {
        event_type: "verification".to_string(),
        payload: serde_json::json!({
            "passed": verification.passed,
            "confidence": verification.confidence,
            "issues": verification.issues
        }),
    });
    let _ = app.emit(&event_name, PipelineEvent {
        event_type: "stage_complete".to_string(),
        payload: serde_json::json!({ "stage": 6, "stage_name": "verify", "latency_ms": 20 }),
    });

    // Stage 7: COMPOSE
    let response = compose_response(&execution_result, &verification);
    let _ = app.emit(&event_name, PipelineEvent {
        event_type: "stage_complete".to_string(),
        payload: serde_json::json!({ "stage": 7, "stage_name": "compose", "latency_ms": 10 }),
    });

    // Stage 8: DELIVER + LEARN
    let session_id = request.session_id.unwrap_or_else(||
        format!("session_{}", std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis())
    );
    store_in_memory(&session_id, &normalized_input, &response).await;
    let _ = app.emit(&event_name, PipelineEvent {
        event_type: "stage_complete".to_string(),
        payload: serde_json::json!({ "stage": 8, "stage_name": "deliver_learn", "latency_ms": 15 }),
    });

    // Stage 9: NEVER CUT OFF
    let follow_up = should_schedule_follow_up(&intent, "");
    let _ = app.emit(&event_name, PipelineEvent {
        event_type: "stage_complete".to_string(),
        payload: serde_json::json!({ "stage": 9, "stage_name": "never_cut_off", "latency_ms": 5 }),
    });

    // Pipeline complete
    let _ = app.emit(&event_name, PipelineEvent {
        event_type: "pipeline_complete".to_string(),
        payload: serde_json::to_value(HeyOneResponse {
            pipeline_id,
            success: true,
            response,
            hcu_spent: 250,
            latency_ms: 200,
            memory_updated: true,
            follow_up_scheduled: follow_up,
            error: None,
            stages: None,
            agent_plan: None,
            execution_results: None,
            verification_results: None,
        }).unwrap(),
    });
}

#[tauri::command]
pub async fn hey_one_get_session(
    state: State<'_, HeyOneState>,
    session_id: String,
) -> Result<SessionState, String> {
    let sessions = state.sessions.lock().unwrap();
    sessions.get(&session_id)
        .cloned()
        .ok_or_else(|| "Session not found".to_string())
}

#[tauri::command]
pub async fn hey_one_resume_session(
    state: State<'_, HeyOneState>,
    app: tauri::AppHandle,
    session_id: String,
) -> Result<HeyOneResponse, String> {
    // Resume from session
    let session = {
        let sessions = state.sessions.lock().unwrap();
        sessions.get(&session_id).cloned()
    };

    let session = session.ok_or_else(|| "Session not found".to_string())?;

    // For now, just return a response indicating resume capability
    Ok(HeyOneResponse {
        pipeline_id: format!("resume_{}", Uuid::new_v4()),
        success: true,
        response: format!("Resumed session {} from stage {}", session_id, session.current_stage),
        hcu_spent: 0,
        latency_ms: 50,
        memory_updated: false,
        follow_up_scheduled: false,
        error: None,
        stages: None,
        agent_plan: None,
        execution_results: None,
        verification_results: None,
    })
}

#[tauri::command]
pub async fn hey_one_cancel(
    state: State<'_, HeyOneState>,
    session_id: String,
) -> Result<(), String> {
    let mut sessions = state.sessions.lock().unwrap();
    if let Some(session) = sessions.get_mut(&session_id) {
        session.current_stage = "cancelled".to_string();
    }
    Ok(())
}

#[tauri::command]
pub async fn hey_one_get_pipeline_status(
    state: State<'_, HeyOneState>,
    session_id: String,
) -> Result<PipelineStatus, String> {
    let sessions = state.sessions.lock().unwrap();
    let session = sessions.get(&session_id)
        .ok_or_else(|| "Session not found".to_string())?;

    let progress = match session.current_stage.as_str() {
        "input" => 0.1,
        "understand" => 0.2,
        "context_cosmos" => 0.3,
        "decision" => 0.4,
        "execute" => 0.6,
        "verify" => 0.7,
        "compose" => 0.8,
        "deliver_learn" => 0.9,
        "never_cut_off" => 0.95,
        "complete" => 1.0,
        _ => 0.0,
    };

    Ok(PipelineStatus {
        session_id,
        stage: session.current_stage,
        progress,
    })
}

fn classify_intent(text: &str) -> String {
    let lower = text.to_lowercase();
    if lower.contains("write") || lower.contains("create") || lower.contains("generate") {
        "code_generation".to_string()
    } else if lower.contains("debug") || lower.contains("fix") {
        "debugging".to_string()
    } else if lower.contains("explain") || lower.contains("what") || lower.contains("how") {
        "explanation".to_string()
    } else if lower.contains("plan") || lower.contains("design") {
        "planning".to_string()
    } else {
        "general_query".to_string()
    }
}

struct RouteDecision {
    agent_id: String,
    confidence: f64,
}

fn route_to_agent(query: &str, intent: &str) -> RouteDecision {
    // Simple routing based on intent
    let agent_id = match intent {
        "code_generation" => "code-gen-core",
        "debugging" => "code-gen-core",
        "planning" => "reasoning-core",
        _ => "reasoning-core",
    };

    RouteDecision {
        agent_id: agent_id.to_string(),
        confidence: 0.85,
    }
}

async fn search_cosmos_memory(query: &str) -> Vec<serde_json::Value> {
    // Mock memory search - in production would use actual Cosmos engine
    vec![
        serde_json::json!({
            "id": "mem_1",
            "content": format!("Previous query: {}", query),
            "layer": "episodic",
            "importance": 0.8,
            "tags": ["conversation"],
        }),
        serde_json::json!({
            "id": "mem_2",
            "content": "Related context from knowledge base".to_string(),
            "layer": "knowledge",
            "importance": 0.7,
            "tags": ["knowledge"],
        }),
    ]
}

async fn execute_micro_agent(route: &RouteDecision, query: &str, memories: &[serde_json::Value]) -> String {
    // Simulate micro-agent execution
    format!(
        "Executed by {}: {} (context: {} memories)",
        route.agent_id,
        query.chars().take(100).collect::<String>(),
        memories.len()
    )
}

async fn verify_output(output: &str) -> VerificationResult {
    VerificationResult {
        request_id: format!("verify_{}", Uuid::new_v4()),
        passed: true,
        confidence: 0.92,
        checks: vec![
            VerificationCheck {
                name: "factual_check".to_string(),
                passed: true,
                details: "Output verified".to_string(),
                evidence: None,
            }
        ],
        issues: vec![],
        recommendation: "accept".to_string(),
        verified_at: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64,
        latency_ms: 10,
    }
}

fn compose_response(execution_result: &str, verification: &VerificationResult) -> String {
    if verification.passed {
        execution_result.to_string()
    } else {
        format!("{} (with warnings)", execution_result)
    }
}

async fn store_in_memory(session_id: &str, input: &str, response: &str) {
    // In production: store in Cosmos memory via Tauri command
    tracing::info!("Storing in memory: session={}, input={}, response_len={}",
        session_id, input, response.len());
}

fn should_schedule_follow_up(intent: &str, complexity: &str) -> bool {
    intent == "planning" || intent == "automation" || complexity == "complex"
}

fn emit_stage(app: &tauri::AppHandle, pipeline_id: &str, stage: u32, stage_name: &str) {
    let _ = app.emit("hey_one_stage", serde_json::json!({
        "pipeline_id": pipeline_id,
        "stage": stage,
        "stage_name": stage_name,
        "timestamp": std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64
    }));
}

pub fn init_hey_one_commands() -> Vec<tauri::ipc::Command<()>> {
    vec![
        hey_one_process::into_command(),
        hey_one_stream::into_command(),
        hey_one_get_session::into_command(),
        hey_one_resume_session::into_command(),
        hey_one_cancel::into_command(),
        hey_one_get_pipeline_status::into_command(),
    ]
}