//! One test per rule of section 5.6 (R1–R12), on the generated inputs and the pass conditions.

use std::time::Duration;

use menura_benchmarks::{
    CallOutcome, InstructionCounts, MEASURED_COMPILATIONS, ModelInputs, ModelShape, Regression,
    Report, SweepCall, SweepMeasure, SweepMeasures, SweepRun, SweepScope, SweepSize,
    WARM_UP_COMPILATIONS, catalog_schema_document, compile_query, lattice_inputs, model_document,
    percentile_99, r1_passes, r2_passes, r3_violations, r9_range_passes, r9_step_passes,
    r10_passes, r11_budget, r11_passes, r12_passes, reference_queries, scenario_queries,
    security_context_document, sweep_checks, sweep_query, total_instructions,
};

fn model_text(shape: &ModelShape) -> String {
    String::from_utf8_lossy(&model_document(shape)).into_owned()
}

fn count_lines(text: &str, prefix: &str) -> usize {
    text.lines().filter(|line| line.starts_with(prefix)).count()
}

fn count_text(text: &str, part: &str) -> usize {
    text.matches(part).count()
}

#[test]
fn r1_model_has_500_datasets_and_5000_fields_and_loads() {
    let shape = ModelShape::r1();
    let text = model_text(&shape);
    assert_eq!(count_lines(&text, "        source: "), 500);
    assert_eq!(count_lines(&text, "          - name: "), 5000);
    ModelInputs::of(&shape).load().unwrap();
}

#[test]
fn r1_load_passes_under_two_seconds() {
    assert!(r1_passes(Duration::from_millis(1999)));
    assert!(!r1_passes(Duration::from_secs(2)));
}

#[test]
fn r2_compile_passes_under_ten_milliseconds() {
    assert!(r2_passes(Duration::from_micros(9999)));
    assert!(!r2_passes(Duration::from_millis(10)));
}

#[test]
fn r3_doubling_at_most_doubles_the_cost_plus_ten_percent() {
    assert!(r3_violations(&[(1, 100), (2, 220), (4, 484)]).is_empty());
    assert_eq!(r3_violations(&[(1, 100), (2, 221), (4, 300)]), vec![2]);
    let shape = ModelShape::reference();
    let sweep = sweep_query(&shape, 64);
    let text = String::from_utf8(sweep.document).unwrap();
    assert_eq!(count_text(&text, r#"{"metric": "#), 64);
    assert_eq!(count_text(&text, "\"star_030.star_030_attribute_"), 64);
    let small = String::from_utf8_lossy(&sweep_query(&shape, 1).document).into_owned();
    assert!(small.contains("\"star_030.star_030_attribute_01\""));
}

#[test]
fn r4_inputs_are_generated_from_fixed_parameters() {
    for shape in [ModelShape::reference(), ModelShape::r1()] {
        assert_eq!(model_document(&shape), model_document(&shape));
        assert_eq!(
            catalog_schema_document(&shape),
            catalog_schema_document(&shape)
        );
        assert_eq!(reference_queries(&shape), reference_queries(&shape));
    }
}

#[test]
fn r5_reference_model_has_the_listed_shape() {
    let shape = ModelShape::reference();
    let text = model_text(&shape);
    assert_eq!(count_lines(&text, "        source: "), 50);
    assert_eq!(count_lines(&text, "          - name: "), 500);
    let metrics = text.split("    metrics:\n").nth(1).unwrap();
    assert_eq!(count_lines(metrics, "      - name: "), 100);
    assert_eq!(count_text(metrics, "\"derived\""), 20);
    assert_eq!(count_text(metrics, "semi_additive"), 10);
    assert_eq!(count_text(metrics, "\"context\""), 10);
    assert_eq!(count_text(&text, "row_access"), 10);
    assert_eq!(count_text(&text, "\"aggregate\""), 2);
}

#[test]
fn r5_reference_queries_compile_with_one_security_context() {
    let shape = ModelShape::reference();
    let handle = ModelInputs::of(&shape).load().unwrap();
    let context = security_context_document();
    let queries = reference_queries(&shape);
    assert_eq!(queries.len(), 20);
    for query in &scenario_queries() {
        compile_query(&handle, query, &context).unwrap();
    }
}

#[test]
fn r6_percentile_of_200_measured_compilations() {
    assert_eq!((WARM_UP_COMPILATIONS, MEASURED_COMPILATIONS), (20, 200));
    let mut times: Vec<Duration> = (1..=200).rev().map(Duration::from_micros).collect();
    times.swap(0, 150);
    assert_eq!(percentile_99(&times), Duration::from_micros(198));
    assert_eq!(percentile_99(&[]), Duration::ZERO);
}

#[test]
fn r7_counts_more_than_ten_percent_above_the_baseline_fail() {
    let baseline = InstructionCounts(
        [
            ("a".to_owned(), 1000),
            ("b".to_owned(), 1000),
            ("d".to_owned(), 1000),
        ]
        .into(),
    );
    let measured = InstructionCounts(
        [
            ("a".to_owned(), 1100),
            ("b".to_owned(), 1101),
            ("c".to_owned(), 1),
        ]
        .into(),
    );
    assert_eq!(
        measured.regressions(&baseline),
        vec![
            Regression::AboveBaseline {
                scenario: "b".to_owned(),
                baseline: 1000,
                measured: 1101
            },
            Regression::MissingBaseline("c".to_owned()),
            Regression::StaleBaseline("d".to_owned()),
        ]
    );
    assert_eq!(
        InstructionCounts::parse(&baseline.render()).unwrap(),
        baseline
    );
    assert_eq!(total_instructions("events: Ir\ntotals: 42\n"), Some(42));
}

#[test]
fn r7_baseline_counts_every_scenario() {
    let baseline =
        InstructionCounts::parse(include_str!("../../../benchmarks/baseline.json")).unwrap();
    let names: Vec<String> = scenario_queries()
        .into_iter()
        .map(|query| query.name)
        .collect();
    let counted: Vec<String> = baseline.0.keys().cloned().collect();
    let mut expected = names.clone();
    expected.sort();
    assert_eq!(counted, expected);
    assert!(baseline.0.values().all(|count| *count > 0));
}

#[test]
fn r8_sweep_models_multiply_r1_and_lattices_have_2k_plus_2_datasets() {
    let r1 = ModelShape::r1();
    for size in SweepSize::ALL {
        let shape = ModelShape::sweep(size);
        let factor = size.factor();
        assert_eq!(shape.star_datasets, r1.star_datasets * factor);
        assert_eq!(shape.chain_datasets, r1.chain_datasets * factor);
        assert_eq!(shape.total_fields, r1.total_fields * factor);
        assert_eq!(shape.metrics(), r1.metrics() * factor);
        assert_eq!(shape.row_policy_datasets, r1.row_policy_datasets * factor);
        let lattice = String::from_utf8(lattice_inputs(size).model).unwrap();
        let layers = size.lattice_layers();
        assert_eq!(layers, 16 * factor);
        assert_eq!(count_lines(&lattice, "        source: "), 2 * layers + 2);
        assert_eq!(count_text(&lattice, "row_access"), 1);
    }
    assert_eq!(ModelShape::sweep(SweepSize::One), r1);
    lattice_inputs(SweepSize::One).load().unwrap();
}

#[test]
fn r8_calls_not_run_until_945_are_reported() {
    assert_eq!(
        SweepCall::running_at(SweepSize::Four, SweepScope::AllCalls),
        vec![
            SweepCall::Load,
            SweepCall::DimensionOnly,
            SweepCall::PropagatedPolicy,
            SweepCall::StarDimensions
        ]
    );
    assert_eq!(
        SweepCall::running_at(SweepSize::Ten, SweepScope::AllCalls),
        vec![SweepCall::Load, SweepCall::DimensionOnly]
    );
    assert_eq!(
        SweepCall::running_at(SweepSize::Two, SweepScope::LoadOnly),
        vec![SweepCall::Load]
    );
    let report = sweep_checks(&measures_of(SweepCall::Load, |factor| 1000 * factor));
    assert!(report.failures.is_empty());
    assert!(
        report.lines.contains(
            &"| R8 | lattice_count on L(160) | not run until #945 | not run |".to_owned()
        )
    );
    assert!(report.lines.contains(
        &"| R8 | q03_propagated_policy on M(10) | not run until #945 | not run |".to_owned()
    ));
}

/// The measures of every call at every size where it runs: `instructions(f)` instructions for
/// `call`; for the others, 1000 for `q01_dimension_only`, whose cost follows the query (R12),
/// and `1000 × f` for the rest; with a constant `sql` length for each compilation.
fn measures_of(call: SweepCall, instructions: impl Fn(u64) -> u64) -> SweepMeasures {
    let mut measures = SweepMeasures::new();
    for size in SweepSize::ALL {
        let factor = u64::try_from(size.factor()).unwrap_or(u64::MAX);
        for running in SweepCall::running_at(size, SweepScope::AllCalls) {
            let cost = if running == call {
                instructions(factor)
            } else if running == SweepCall::DimensionOnly {
                1000
            } else {
                1000 * factor
            };
            let measure = SweepMeasure {
                instructions: cost,
                sql_bytes: running.compiles().then_some(600),
            };
            measures.insert((running, size), measure);
        }
    }
    measures
}

#[test]
fn r8_a_call_that_runs_without_a_measure_fails() {
    let mut missing = measures_of(SweepCall::Load, |factor| 1000 * factor);
    missing.remove(&(SweepCall::PropagatedPolicy, SweepSize::Four));
    assert_eq!(
        failures(&sweep_checks(&missing)),
        vec!["R8: q03_propagated_policy on M(4) (no measure)"]
    );
    let mut zero = measures_of(SweepCall::Load, |factor| 1000 * factor);
    if let Some(measure) = zero.get_mut(&(SweepCall::ChainEnd, SweepSize::Two)) {
        measure.instructions = 0;
    }
    let report = sweep_checks(&zero);
    assert!(
        report
            .failures
            .contains(&"R8: q16_chain_end on M(2) (0 Ir)".to_owned())
    );
    let empty = sweep_checks(&SweepMeasures::new());
    assert!(
        empty
            .failures
            .contains(&"R8: load on M(10) (no measure)".to_owned())
    );
}

fn failures(report: &Report) -> Vec<&str> {
    report.failures.iter().map(String::as_str).collect()
}

#[test]
fn r9_cost_grows_at_most_linearly_plus_ten_percent() {
    assert!(r9_step_passes((1, 100), (2, 220)));
    assert!(!r9_step_passes((1, 100), (2, 221)));
    assert!(r9_step_passes((4, 400), (10, 1100)));
    assert!(!r9_step_passes((4, 400), (10, 1101)));
    assert!(r9_range_passes(100, 1200));
    assert!(!r9_range_passes(100, 1201));
    let linear = measures_of(SweepCall::Load, |factor| 1000 * factor);
    assert!(sweep_checks(&linear).failures.is_empty());
    let steep = measures_of(SweepCall::Load, |factor| 1000 * factor * factor);
    assert_eq!(
        failures(&sweep_checks(&steep)),
        vec![
            "R9: instructions of load, M(1) to M(2) (x4.00 (limit x2.20))",
            "R9: instructions of load, M(2) to M(4) (x4.00 (limit x2.20))",
            "R9: instructions of load, M(4) to M(10) (x6.25 (limit x2.75))",
            "R9: instructions of load, M(1) to M(10) (x100.00 (limit x12.00))",
        ]
    );
    let reported = measures_of(SweepCall::PropagatedPolicy, |factor| 1000 * factor * factor);
    let report = sweep_checks(&reported);
    assert!(report.failures.is_empty());
    assert!(
        report
            .lines
            .iter()
            .any(|line| line.ends_with("over (reported) |"))
    );
}

#[test]
fn r10_compile_on_r1_passes_under_100_milliseconds() {
    assert!(r10_passes(Duration::from_micros(99_999)));
    assert!(!r10_passes(Duration::from_millis(100)));
}

#[test]
fn r11_peak_stays_under_64_mib_plus_64_times_the_input() {
    assert_eq!(r11_budget(1), 64 * 1024 * 1024 + 64);
    assert!(r11_passes(64 * 1024 * 1024 + 63, 1));
    assert!(!r11_passes(64 * 1024 * 1024 + 64, 1));
    let run = SweepRun {
        outcomes: vec![
            CallOutcome {
                call: SweepCall::Load,
                sql_bytes: None,
            },
            CallOutcome {
                call: SweepCall::DimensionOnly,
                sql_bytes: Some(626),
            },
        ],
        input_bytes: 1_715_984,
    };
    let text = run.render(Some(64_438_272));
    assert_eq!(
        text,
        "input_bytes 1715984\nload -\nq01_dimension_only 626\npeak_bytes 64438272\n"
    );
    assert_eq!(SweepRun::parse(&text).unwrap(), (run, Some(64_438_272)));
}

#[test]
fn r12_q01_on_m10_is_checked_against_one_and_a_half_times_m1() {
    assert!(r12_passes(1000, 1500));
    assert!(!r12_passes(1000, 1501));
    let flat = measures_of(SweepCall::DimensionOnly, |_| 1000);
    let report = sweep_checks(&flat);
    assert!(report.lines.contains(
        &"| R12 | instructions of q01_dimension_only, M(1) to M(10) | x1.00 (limit x1.50) | pass |"
            .to_owned()
    ));
    assert!(report.failures.is_empty());
    let steep = measures_of(SweepCall::DimensionOnly, |factor| 1000 + 60 * factor);
    let report = sweep_checks(&steep);
    assert!(report.lines.contains(
        &"| R12 | instructions of q01_dimension_only, M(1) to M(10) | x1.50 (limit x1.50) | FAIL |"
            .to_owned()
    ));
    assert_eq!(report.failures.len(), 1);
    assert!(report.failures[0].contains("R12"));
}
