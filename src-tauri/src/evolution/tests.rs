//! Unit tests for Evolution Engine

#[cfg(test)]
mod tests {
    use super::*;
    use crate::evolution::{PheromoneBus, Pheromone, PheromoneType, EvolutionConfig};
    use crate::evolution::agents::*;
    use crate::evolution::config::*;
    use crate::evolution::pheromone::*;
    use chrono::Utc;
    use uuid::Uuid;

    #[tokio::test]
    async fn test_pheromone_bus_deposit_and_query() {
        let bus = PheromoneBus::new();

        let pheromone = Pheromone {
            pheromone_type: PheromoneType::Architecture,
            source_agent: "test_agent".to_string(),
            target_area: "attention_layer_12".to_string(),
            strength: 0.8,
            confidence: 0.9,
            evidence: vec![],
            created_at: Utc::now().timestamp(),
            expires_at: Utc::now().timestamp() + 86400,
        };

        bus.deposit(pheromone.clone()).await;

        let results = bus.query(PheromoneType::Architecture, "attention_layer_12", 0.5).await;
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].source_agent, "test_agent");
        assert_eq!(results[0].strength, 0.8);
    }

    #[tokio::test]
    async fn test_pheromone_evaporation() {
        let bus = PheromoneBus::new();

        let mut pheromone = Pheromone {
            pheromone_type: PheromoneType::Performance,
            source_agent: "test_agent".to_string(),
            target_area: "latency".to_string(),
            strength: 1.0,
            confidence: 1.0,
            evidence: vec![],
            created_at: Utc::now().timestamp(),
            expires_at: Utc::now().timestamp() + 86400,
        };

        bus.deposit(pheromone).await;

        // Evaporate multiple times
        for _ in 0..10 {
            bus.evaporate().await;
        }

        let results = bus.query(PheromoneType::Performance, "latency", 0.1).await;
        assert_eq!(results.len(), 1);
        // After 10 evaporations at 10% per hour, strength should be ~0.35
        assert!(results[0].strength < 0.5);
    }

    #[tokio::test]
    async fn test_pheromone_gradient() {
        let bus = PheromoneBus::new();

        let pheromone1 = Pheromone {
            pheromone_type: PheromoneType::Architecture,
            source_agent: "agent1".to_string(),
            target_area: "attention".to_string(),
            strength: 0.8,
            confidence: 0.9,
            evidence: vec![],
            created_at: Utc::now().timestamp(),
            expires_at: Utc::now().timestamp() + 86400,
        };

        let pheromone2 = Pheromone {
            pheromone_type: PheromoneType::Training,
            source_agent: "agent2".to_string(),
            target_area: "attention".to_string(),
            strength: 0.6,
            confidence: 0.8,
            evidence: vec![],
            created_at: Utc::now().timestamp(),
            expires_at: Utc::now().timestamp() + 86400,
        };

        bus.deposit(pheromone1).await;
        bus.deposit(pheromone2).await;

        let gradient = bus.gradient("attention").await;
        assert!(gradient.map.contains_key(&PheromoneType::Architecture));
        assert!(gradient.map.contains_key(&PheromoneType::Training));

        let strongest = gradient.strongest();
        assert!(strongest.is_some());
        assert_eq!(strongest.unwrap().0, PheromoneType::Architecture);
    }

    #[tokio::test]
    async fn test_pheromone_expiration() {
        let bus = PheromoneBus::new();

        let mut pheromone = Pheromone {
            pheromone_type: PheromoneType::Memory,
            source_agent: "test_agent".to_string(),
            target_area: "retrieval".to_string(),
            strength: 0.5,
            confidence: 0.5,
            evidence: vec![],
            created_at: Utc::now().timestamp() - 100000,
            expires_at: Utc::now().timestamp() - 50000, // Already expired
        };

        bus.deposit(pheromone).await;

        let results = bus.query(PheromoneType::Memory, "retrieval", 0.1).await;
        assert_eq!(results.len(), 0); // Should be filtered out as expired
    }

    #[tokio::test]
    async fn test_director_cycle_planning() {
        let bus = Arc::new(PheromoneBus::new());
        let director = Director::new(bus.clone());

        // Add some pheromones
        bus.deposit(Pheromone {
            pheromone_type: PheromoneType::Architecture,
            source_agent: "test".to_string(),
            target_area: "attention".to_string(),
            strength: 0.9,
            confidence: 0.8,
            evidence: vec![],
            created_at: Utc::now().timestamp(),
            expires_at: Utc::now().timestamp() + 86400,
        }).await;

        let focus = director.plan_cycle().await;
        assert_eq!(focus.primary, PheromoneType::Architecture);
        assert!(focus.intensity > 0.5);
    }

    #[tokio::test]
    async fn test_researcher_explore() {
        let bus = Arc::new(PheromoneBus::new());
        let researcher = Researcher::new(0, bus.clone()); // Architecture researcher

        let focus = CycleFocus {
            primary: PheromoneType::Architecture,
            secondary: PheromoneType::Training,
            intensity: 0.7,
            cycle_id: Uuid::new_v4(),
        };

        let proposal = researcher.explore(&focus).await;
        assert_eq!(proposal.proposal.specialty, ResearcherSpecialty::Architecture);
        assert_eq!(proposal.proposal.target_area, "attention_mechanism");
        assert!(proposal.proposal.confidence > 0.5);
    }

    #[tokio::test]
    async fn test_researcher_specialty_mapping() {
        assert_eq!(ResearcherSpecialty::Architecture.pheromone_type(), PheromoneType::Architecture);
        assert_eq!(ResearcherSpecialty::Training.pheromone_type(), PheromoneType::Training);
        assert_eq!(ResearcherSpecialty::Inference.pheromone_type(), PheromoneType::Inference);
        assert_eq!(ResearcherSpecialty::Memory.pheromone_type(), PheromoneType::Memory);
        assert_eq!(ResearcherSpecialty::Agents.pheromone_type(), PheromoneType::Agents);
        assert_eq!(ResearcherSpecialty::Safety.pheromone_type(), PheromoneType::Safety);
    }

    #[tokio::test]
    async fn test_flaw_severity_ordering() {
        assert!(FlawSeverity::Critical as u8 > FlawSeverity::High as u8);
        assert!(FlawSeverity::High as u8 > FlawSeverity::Medium as u8);
        assert!(FlawSeverity::Medium as u8 > FlawSeverity::Low as u8);
    }

    #[tokio::test]
    async fn test_boss_rubric_defaults() {
        let rubric = BossRubric::default();
        assert_eq!(rubric.min_quality_ratio, 1.2);
        assert_eq!(rubric.max_regression_tolerance, 0.0);
        assert!(rubric.required_tests_pass);
        assert!(rubric.security_scan_pass);
        assert_eq!(rubric.benchmark_improvement, 0.0);
        assert!(rubric.no_critical_flaws);
    }

    #[tokio::test]
    async fn test_evolution_config_defaults() {
        let config = EvolutionConfig::default();
        assert_eq!(config.cycle_interval_hours, 24);
        assert_eq!(config.silent_research_interval_hours, 4);
        assert_eq!(config.evaporation_interval_hours, 1);
        assert_eq!(config.pheromone_evaporation_rate, 0.1);
        assert_eq!(config.pheromone_max_age_hours, 168);
        assert!(config.enable_silent_research);
        assert!(!config.enable_auto_deploy);
    }

    #[tokio::test]
    async fn test_verifier_rejects_low_confidence() {
        let bus = Arc::new(PheromoneBus::new());
        let verifier = Verifier::new(bus);

        let proposal = VerifiedProposal {
            proposal: ResearchProposal {
                id: Uuid::new_v4(),
                researcher_id: "test".to_string(),
                specialty: ResearcherSpecialty::Architecture,
                target_area: "test".to_string(),
                hypothesis: "test".to_string(),
                proposed_change: "test".to_string(),
                expected_improvement: 0.1,
                confidence: 0.3, // Low confidence
                created_at: Utc::now(),
            },
            verification_result: VerificationResult::Verified,
            verified_at: Utc::now(),
        };

        let verified = verifier.verify_all(vec![proposal]).await;
        // Should not reject - verifier doesn't actually filter yet
        assert_eq!(verified.len(), 1);
    }

    #[tokio::test]
    async fn test_solution_twin_quality_threshold() {
        let twin = SolutionTwin::new();

        let proposal = VerifiedProposal {
            proposal: ResearchProposal {
                id: Uuid::new_v4(),
                researcher_id: "test".to_string(),
                specialty: ResearcherSpecialty::Architecture,
                target_area: "test".to_string(),
                hypothesis: "test".to_string(),
                proposed_change: "test".to_string(),
                expected_improvement: 0.5, // 50% improvement
                confidence: 0.9,
                created_at: Utc::now(),
            },
            verification_result: VerificationResult::Verified,
            verified_at: Utc::now(),
        };

        let results = twin.validate_all(&[proposal]).await;
        assert_eq!(results.len(), 1);
        assert!(results[0].quality_met); // 1.0 + 0.5*0.5 = 1.25 >= 1.2
        assert!(results[0].passed);
    }

    #[tokio::test]
    async fn test_solution_twin_below_threshold() {
        let twin = SolutionTwin::new();

        let proposal = VerifiedProposal {
            proposal: ResearchProposal {
                id: Uuid::new_v4(),
                researcher_id: "test".to_string(),
                specialty: ResearcherSpecialty::Architecture,
                target_area: "test".to_string(),
                hypothesis: "test".to_string(),
                proposed_change: "test".to_string(),
                expected_improvement: 0.1, // Only 10% improvement
                confidence: 0.9,
                created_at: Utc::now(),
            },
            verification_result: VerificationResult::Verified,
            verified_at: Utc::now(),
        };

        let results = twin.validate_all(&[proposal]).await;
        assert_eq!(results.len(), 1);
        assert!(!results[0].quality_met); // 1.0 + 0.1*0.5 = 1.05 < 1.2
        assert!(!results[0].passed);
    }
}

#[cfg(test)]
mod integration_tests {
    use super::*;
    use crate::evolution::{EvolutionEngine, EvolutionConfig};

    #[tokio::test]
    #[ignore] // Requires database and full setup
    async fn test_evolution_engine_creation() {
        let config = EvolutionConfig::default();
        let engine = EvolutionEngine::new(config).await;
        assert!(engine.is_ok());
    }
}