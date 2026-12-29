//! Compute nearest-rank percentiles within a trial, then compare the
//! medians of the trial values. Inputs are integer microseconds and milli-MB.
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::input::{Conditions, MAX_MEMORY, MAX_RUNS, MAX_US, tag};
use crate::Result;

pub(super) const INVALID: &str =
	"Informe de rendimiento incompleto o contradictorio. Repite profile diff con los registros originales.";

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Samples {
	pub(super) conditions: Conditions,
	pub(super) base: Series,
	pub(super) candidate: Series,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Series {
	pub(super) build: String,
	pub(super) runs: Vec<Trial>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct Trial {
	pub(super) main_us: Time,
	pub(super) physics_us: Time,
	pub(super) memory_milli_mb: [u32; 2],
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Time {
	pub(super) p50: u32,
	pub(super) p95: u32,
	pub(super) peak: u32,
}

impl Time {
	fn measure(mut ticks: Vec<u32>) -> Self {
		ticks.sort_unstable();
		Self {
			p50: ticks[ticks.len().div_ceil(2) - 1],
			p95: ticks[(ticks.len() * 95).div_ceil(100) - 1],
			peak: ticks[ticks.len() - 1],
		}
	}
	const fn valid(self) -> bool {
		self.p50 <= self.p95 && self.p95 <= self.peak && self.peak <= MAX_US
	}
}

impl Trial {
	pub(super) fn measure(interleaved: &[u32], memory: [u32; 2]) -> Result<Self> {
		if interleaved.is_empty() || !interleaved.len().is_multiple_of(2) {
			return Err(INVALID.into());
		}
		let time = |start| Time::measure(interleaved.iter().skip(start).step_by(2).copied().collect());
		let result = Self {
			main_us: time(0),
			physics_us: time(1),
			memory_milli_mb: memory,
		};
		if result.main_us.p50 == 0 {
			return Err("La métrica principal no proporciona tiempos válidos. Comprueba el contexto de Play.".into());
		}
		Ok(result)
	}
	fn valid(&self) -> bool {
		self.main_us.valid()
			&& self.main_us.p50 > 0
			&& self.physics_us.valid()
			&& self.memory_milli_mb.iter().all(|n| *n <= MAX_MEMORY)
	}
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct Span {
	pub(super) min: u32,
	pub(super) median: u32,
	pub(super) max: u32,
}

impl Series {
	fn valid(&self) -> bool {
		tag(&self.build) && (1..=MAX_RUNS).contains(&self.runs.len()) && self.runs.iter().all(Trial::valid)
	}
	fn span(&self, metric: impl Fn(&Trial) -> u32) -> Span {
		let mut numbers: Vec<u32> = self.runs.iter().map(metric).collect();
		numbers.sort_unstable();
		let n = numbers.len();
		let median = (numbers[(n - 1) / 2] + numbers[n / 2]).div_ceil(2);
		Span {
			min: numbers[0],
			median,
			max: numbers[n - 1],
		}
	}
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct Limits {
	pub(super) min_runs: usize,
	pub(super) max_regression_us: Option<u32>,
	pub(super) max_p95_us: Option<u32>,
	pub(super) max_physics_us: Option<u32>,
}

impl Limits {
	fn valid(self) -> bool {
		(1..=MAX_RUNS).contains(&self.min_runs)
			&& [self.max_regression_us, self.max_p95_us, self.max_physics_us]
				.into_iter()
				.flatten()
				.all(|n| n <= MAX_US)
	}
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Change {
	pub(super) base: Span,
	pub(super) candidate: Span,
	pub(super) delta: i64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Report {
	kind: &'static str,
	schema_version: u8,
	pub(super) ok: bool,
	pub(super) example: bool,
	pub(super) metric: &'static str,
	pub(super) samples: Samples,
	pub(super) limits: Limits,
	pub(super) main_p50_us: Change,
	pub(super) main_p95_us: Change,
	pub(super) physics_p95_us: Change,
	pub(super) memory_end_milli_mb: Change,
	pub(super) failures: Vec<&'static str>,
}

impl Samples {
	pub(super) fn report(self, limits: Limits, example: bool) -> Result<Report> {
		if !self.conditions.valid()
			|| example != (self.conditions.engine == "Simulado")
			|| !self.base.valid()
			|| !self.candidate.valid()
			|| self.base.build == self.candidate.build
			|| !limits.valid()
		{
			return Err(INVALID.into());
		}
		let change = |metric: fn(&Trial) -> u32| {
			let base = self.base.span(metric);
			let candidate = self.candidate.span(metric);
			Change {
				base,
				candidate,
				delta: i64::from(candidate.median) - i64::from(base.median),
			}
		};
		let main_p50_us = change(|r| r.main_us.p50);
		let main_p95_us = change(|r| r.main_us.p95);
		let physics_p95_us = change(|r| r.physics_us.p95);
		let memory_end_milli_mb = change(|r| r.memory_milli_mb[1]);
		let mut failures = Vec::new();
		if self.base.runs.len().min(self.candidate.runs.len()) < limits.min_runs {
			failures.push("minRuns");
		}
		if limits
			.max_regression_us
			.is_some_and(|n| main_p95_us.delta > i64::from(n))
		{
			failures.push("maxRegressionMs");
		}
		if limits.max_p95_us.is_some_and(|n| main_p95_us.candidate.median > n) {
			failures.push("maxP95Ms");
		}
		if limits
			.max_physics_us
			.is_some_and(|n| physics_p95_us.candidate.median > n)
		{
			failures.push("maxPhysicsMs");
		}
		Ok(Report {
			kind: "profile",
			schema_version: 1,
			ok: failures.is_empty(),
			example,
			metric: if self.conditions.side == "client" {
				"FrameTime"
			} else {
				"HeartbeatTime"
			},
			samples: self,
			limits,
			main_p50_us,
			main_p95_us,
			physics_p95_us,
			memory_end_milli_mb,
			failures,
		})
	}

	pub(super) fn demo() -> Result<Self> {
		fn series(name: &str, extra: u32) -> Result<Series> {
			let mut runs = Vec::new();
			for offset in [0, 100, 200] {
				let mut us = Vec::new();
				for i in 0..300 {
					let slow = i % 10 == 0;
					us.push(if slow { 17_000 + extra + offset } else { 14_000 + offset });
					us.push(if slow { 1_800 + extra / 2 + offset } else { 800 });
				}
				runs.push(Trial::measure(&us, [460_000, 467_000 + extra])?);
			}
			Ok(Series {
				build: name.to_owned(),
				runs,
			})
		}
		Ok(Self {
			conditions: Conditions {
				side: "client".into(),
				scene: "Puente".into(),
				setup: "Ejemplo".into(),
				engine: "Simulado".into(),
				frames: 300,
				warmup: 60,
				width: 1280,
				height: 720,
				players: 1,
			},
			base: series("Inicial", 0)?,
			candidate: series("Prueba", 2500)?,
		})
	}
}

pub(super) fn validate(data: &Value) -> Result<Report> {
	let example = data["example"].as_bool().ok_or(INVALID)?;
	let samples = serde_json::from_value::<Samples>(data["samples"].clone()).map_err(|_| INVALID)?;
	let limits = serde_json::from_value::<Limits>(data["limits"].clone()).map_err(|_| INVALID)?;
	let report = samples.report(limits, example)?;
	if json!(&report) != *data || (example && json!(Samples::demo()?) != data["samples"]) {
		return Err(INVALID.into());
	}
	Ok(report)
}
