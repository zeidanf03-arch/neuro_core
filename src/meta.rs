//! وحدة تطوير التطوير (Meta-Development) لنواة neuro_core
//! تراقب أداء الجلسة، تحلل الانحرافات والأخطاء، وتُكيّف معايير التشغيل بأمان في بيئة no_std.

/// سياسة التكيّف الذاتي للنظام
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdaptationMode {
    /// وضع المراقبة فقط: يسجل المؤشرات ويقترح التحسين دون تغيير المعايير
    ObserveOnly,
    /// وضع التكيّف المقيد: يضبط سقف الانحراف ضمن حدود صلبة (min..=max)
    BoundedAutoTune,
}

/// مؤشرات الأداء التي يجمعها محرك التطوير الذاتي
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SessionTelemetry {
    pub accepted_syncs: u32,
    pub rejected_syncs: u32,
    pub invalid_transitions: u32,
    pub veto_count: u32,
}

impl SessionTelemetry {
    pub const fn new() -> Self {
        Self {
            accepted_syncs: 0,
            rejected_syncs: 0,
            invalid_transitions: 0,
            veto_count: 0,
        }
    }

    /// نسبة الاستقرار من 0 إلى 100
    pub fn stability_score(&self) -> u8 {
        let total_events = u64::from(self.accepted_syncs)
            + u64::from(self.rejected_syncs)
            + u64::from(self.invalid_transitions)
            + u64::from(self.veto_count);

        if total_events == 0 {
            return 100;
        }

        let stable = u64::from(self.accepted_syncs) * 100;
        (stable / total_events) as u8
    }
}

impl Default for SessionTelemetry {
    fn default() -> Self {
        Self::new()
    }
}

/// قرار التطوير الناتج عن تحليل الأداء
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvolutionAction {
    /// لا حاجة لأي تغيير؛ الأداء مستقر
    Hold,
    /// تضييق سقف الانحراف لرفع الأمان بعد تكرار الرفض أو الفيتو
    TightenDriftLimit { new_limit: u64 },
    /// توسيع سقف الانحراف تدريجياً عند استقرار الجلسة لفترة طويلة
    RelaxDriftLimit { new_limit: u64 },
    /// توصية بإعادة ضبط الجلسة والعودة إلى Idle للمراجعة
    RecommendReset,
}

/// محرك "تطوير التطوير"
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MetaGovernor {
    mode: AdaptationMode,
    current_drift_limit: u64,
    min_drift_limit: u64,
    max_drift_limit: u64,
    telemetry: SessionTelemetry,
}

impl MetaGovernor {
    pub const fn new(
        mode: AdaptationMode,
        initial_drift_limit: u64,
        min_drift_limit: u64,
        max_drift_limit: u64,
    ) -> Self {
        Self {
            mode,
            current_drift_limit: initial_drift_limit,
            min_drift_limit,
            max_drift_limit,
            telemetry: SessionTelemetry::new(),
        }
    }

    pub const fn current_drift_limit(&self) -> u64 {
        self.current_drift_limit
    }

    pub const fn mode(&self) -> AdaptationMode {
        self.mode
    }

    pub const fn telemetry(&self) -> &SessionTelemetry {
        &self.telemetry
    }

    pub fn record_sync_ok(&mut self) {
        self.telemetry.accepted_syncs = self.telemetry.accepted_syncs.saturating_add(1);
    }

    pub fn record_sync_rejected(&mut self) {
        self.telemetry.rejected_syncs = self.telemetry.rejected_syncs.saturating_add(1);
    }

    pub fn record_invalid_transition(&mut self) {
        self.telemetry.invalid_transitions = self.telemetry.invalid_transitions.saturating_add(1);
    }

    pub fn record_veto(&mut self) {
        self.telemetry.veto_count = self.telemetry.veto_count.saturating_add(1);
    }

    /// تحليل الحالة واقتراح (أو تطبيق) خطوة التطوير التالية
    pub fn evaluate_and_evolve(&mut self) -> EvolutionAction {
        let score = self.telemetry.stability_score();

        let action = if self.telemetry.veto_count >= 2 || score < 50 {
            EvolutionAction::RecommendReset
        } else if self.telemetry.rejected_syncs > 0
            && self.current_drift_limit > self.min_drift_limit
        {
            let new_limit = self
                .current_drift_limit
                .saturating_sub(1)
                .max(self.min_drift_limit);
            EvolutionAction::TightenDriftLimit { new_limit }
        } else if score >= 95
            && self.telemetry.accepted_syncs >= 10
            && self.current_drift_limit < self.max_drift_limit
        {
            let new_limit = self
                .current_drift_limit
                .saturating_add(1)
                .min(self.max_drift_limit);
            EvolutionAction::RelaxDriftLimit { new_limit }
        } else {
            EvolutionAction::Hold
        };

        if matches!(self.mode, AdaptationMode::BoundedAutoTune) {
            match action {
                EvolutionAction::TightenDriftLimit { new_limit }
                | EvolutionAction::RelaxDriftLimit { new_limit } => {
                    self.current_drift_limit = new_limit;
                }
                _ => {}
            }
        }

        action
    }

    /// تصفير العدادات بعد دورة تطوير ناجحة
    pub fn reset_telemetry(&mut self) {
        self.telemetry = SessionTelemetry::new();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tightens_limit_on_sync_rejection_in_autotune() {
        let mut governor = MetaGovernor::new(AdaptationMode::BoundedAutoTune, 5, 2, 10);
        governor.record_sync_ok();
        governor.record_sync_ok();
        governor.record_sync_rejected();

        let action = governor.evaluate_and_evolve();
        assert_eq!(action, EvolutionAction::TightenDriftLimit { new_limit: 4 });
        assert_eq!(governor.current_drift_limit(), 4);
    }

    #[test]
    fn observe_only_recommends_without_changing_the_limit() {
        let mut governor = MetaGovernor::new(AdaptationMode::ObserveOnly, 5, 2, 10);
        governor.record_sync_ok();
        governor.record_sync_rejected();

        assert_eq!(
            governor.evaluate_and_evolve(),
            EvolutionAction::TightenDriftLimit { new_limit: 4 }
        );
        assert_eq!(governor.current_drift_limit(), 5);
    }

    #[test]
    fn recommends_reset_on_repeated_veto() {
        let mut governor = MetaGovernor::new(AdaptationMode::ObserveOnly, 5, 2, 10);
        governor.record_veto();
        governor.record_veto();

        assert_eq!(
            governor.evaluate_and_evolve(),
            EvolutionAction::RecommendReset
        );
    }

    #[test]
    fn relaxes_limit_only_when_highly_stable() {
        let mut governor = MetaGovernor::new(AdaptationMode::BoundedAutoTune, 5, 2, 10);
        for _ in 0..10 {
            governor.record_sync_ok();
        }

        let action = governor.evaluate_and_evolve();
        assert_eq!(action, EvolutionAction::RelaxDriftLimit { new_limit: 6 });
        assert_eq!(governor.current_drift_limit(), 6);
    }

    #[test]
    fn stability_score_handles_large_counters_and_empty_telemetry() {
        assert_eq!(SessionTelemetry::new().stability_score(), 100);
        let telemetry = SessionTelemetry {
            accepted_syncs: u32::MAX,
            rejected_syncs: u32::MAX,
            invalid_transitions: u32::MAX,
            veto_count: u32::MAX,
        };
        assert_eq!(telemetry.stability_score(), 25);
    }
}
