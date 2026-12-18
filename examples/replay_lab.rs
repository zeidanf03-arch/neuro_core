use neuro_core::evolution_gate::{ContinuousEvolutionGate, EvolutionReport, GateStatus};
use neuro_core::meta::{AdaptationMode, EvolutionAction, MetaGovernor};

fn status_label(status: GateStatus) -> &'static str {
    match status {
        GateStatus::Applied(EvolutionAction::Hold) => "applied:hold",
        GateStatus::Applied(EvolutionAction::TightenDriftLimit { .. }) => "applied:tighten",
        GateStatus::Applied(EvolutionAction::RelaxDriftLimit { .. }) => "applied:relax",
        GateStatus::Applied(EvolutionAction::RecommendReset) => "applied:reset",
        GateStatus::CoolingDown { .. } => "cooldown",
        GateStatus::BudgetExhausted => "budget_exhausted",
    }
}

fn print_report(report: EvolutionReport) {
    println!(
        "{},{},{},{},{}",
        report.tick,
        report.previous_limit,
        report.current_limit,
        report.stability_score,
        status_label(report.status)
    );
}

fn main() {
    let governor = MetaGovernor::new(AdaptationMode::BoundedAutoTune, 5, 2, 8);
    let mut gate = ContinuousEvolutionGate::new(governor, 2, 3, 10, true);

    println!("tick,prev_limit,curr_limit,stability,status");
    for tick in 1..=30 {
        let report = match tick {
            1..=10 => gate.observe_sync_and_evolve(true),
            11 => gate.observe_sync_and_evolve(false),
            16 | 17 => gate.observe_veto_and_evolve(),
            _ => gate.observe_sync_and_evolve(true),
        };
        print_report(report);
    }
}
