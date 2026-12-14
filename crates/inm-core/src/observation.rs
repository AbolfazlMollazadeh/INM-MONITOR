//! Typed observations. No wire format or implicit numeric defaults.
use std::time::SystemTime;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ObservationId(pub u64);
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MetricId(pub &'static str);
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SourceId(pub &'static str);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    Process,
    Host,
    Outbound,
    ExternalInbound,
    PanelAggregate,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Provenance {
    Local,
    Agent,
    PanelApi,
    External,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    Seconds,
    Bytes,
    Count,
    Ratio,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    Timeout,
    Read,
    Invalid,
    Permission,
    Internal,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Finite(f64);
impl Finite {
    pub fn new(value: f64) -> Option<Self> {
        value.is_finite().then_some(Self(value))
    }
    pub fn get(self) -> f64 {
        self.0
    }
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Value {
    Unsigned(u64),
    Real(Finite),
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Availability {
    Measured(Value),
    Unavailable,
    Unsupported,
    Failed(Failure),
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Freshness {
    Fresh,
    Stale,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Observation {
    pub id: ObservationId,
    pub source: SourceId,
    pub metric: MetricId,
    pub observed_at: SystemTime,
    pub scope: Scope,
    pub provenance: Provenance,
    pub unit: Unit,
    pub availability: Availability,
    pub freshness: Freshness,
}

impl Observation {
    pub fn current_value(&self) -> Option<Value> {
        match (self.freshness, self.availability) {
            (Freshness::Fresh, Availability::Measured(value)) => Some(value),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn missing_and_stale_are_never_current() {
        let mut sample = Observation {
            id: ObservationId(1),
            source: SourceId("fixture"),
            metric: MetricId("count"),
            observed_at: SystemTime::UNIX_EPOCH,
            scope: Scope::Host,
            provenance: Provenance::Local,
            unit: Unit::Count,
            availability: Availability::Unavailable,
            freshness: Freshness::Fresh,
        };
        for state in [
            Availability::Unavailable,
            Availability::Unsupported,
            Availability::Failed(Failure::Read),
        ] {
            sample.availability = state;
            assert_eq!(sample.current_value(), None);
        }
        for n in [0, 5] {
            sample.freshness = Freshness::Fresh;
            sample.availability = Availability::Measured(Value::Unsigned(n));
            assert_eq!(sample.current_value(), Some(Value::Unsigned(n)));
            sample.freshness = Freshness::Stale;
            assert_eq!(sample.current_value(), None);
        }
    }
    #[test]
    fn rejects_nonfinite_values() {
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert!(Finite::new(bad).is_none());
        }
        assert_eq!(Finite::new(0.5).unwrap().get(), 0.5);
    }
}
