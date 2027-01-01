//! Price alert engine - tracks thresholds and triggers

use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Condition {
    Above,
    Below,
}

impl Condition {
    pub fn check(&self, current: f64, threshold: f64) -> bool {
        match self {
            Condition::Above => current > threshold,
            Condition::Below => current < threshold,
        }
    }
}

#[derive(Debug, Clone)]
pub struct PriceAlert {
    pub symbol: String,
    pub price: f64,
    pub condition: Condition,
    pub triggered: bool,
}

impl PriceAlert {
    pub fn new(symbol: impl Into<String>, price: f64, condition: Condition) -> Self {
        Self {
            symbol: symbol.into(),
            price,
            condition,
            triggered: false,
        }
    }
}

pub struct AlertEngine {
    alerts: HashMap<String, PriceAlert>,
}

impl AlertEngine {
    pub fn new() -> Self {
        Self {
            alerts: HashMap::new(),
        }
    }

    pub fn add(&mut self, alert: PriceAlert) {
        self.alerts.insert(alert.symbol.clone(), alert);
    }

    pub fn update(&mut self, symbol: &str, price: f64) -> Vec<(String, Condition)> {
        let mut triggered = Vec::new();

        if let Some(alert) = self.alerts.get_mut(symbol) {
            if !alert.triggered && alert.condition.check(price, alert.price) {
                alert.triggered = true;
                triggered.push((alert.symbol.clone(), alert.condition));
            }
            // Reset triggered if price crosses back
            if alert.triggered && alert.condition.check(price, alert.price) == false {
                alert.triggered = false;
            }
        }

        triggered
    }

    pub fn clear(&mut self) {
        for alert in self.alerts.values_mut() {
            alert.triggered = false;
        }
    }
}

impl Default for AlertEngine {
    fn default() -> Self {
        Self::new()
    }
}