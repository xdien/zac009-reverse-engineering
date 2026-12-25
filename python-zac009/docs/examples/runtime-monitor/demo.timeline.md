# ZAC-009 Runtime Input Source Monitor — Timeline Correlation

- data_origin: **synthetic_demo**
- **SYNTHETIC DEMO DATA — NOT HARDWARE MEASUREMENT**
- duration_ms: 4000
- interval_ms: 250
- samples: 16; markers: 5; errors: 0
- PB8/PB9 identities and G0[0] source names are PROVISIONAL/UNVERIFIED until runtime verification; no G0[0] value is assigned an official source name.
- source: `ZAC009.mock (SYNTHETIC DEMO)`

## Logic analyzer import

- file: `python-zac009/docs/examples/runtime-monitor/demo-analyzer.csv`
- format: logic_csv
- analyzer_model: unknown / not identified (tools: sigrok-cli/PulseView)
- PB8/PB9 identities: PROVISIONAL (channel mapping must be verified on bench)
- offset_ms (monitor elapsed = capture + offset): 0.0
- alignment: explicit --analyzer-offset-ms
- edges: 4

## Correlation timeline

| t_elapsed_ms | t_mono_ms | source | event | detail | provisional |
|---:|---:|---|---|---|---|
| 200.0 | 578722116 | demo_schedule | MARKER:RCA_ACTIVE | operator event marker | yes |
| 800.0 | 578722716 | demo_schedule | MARKER:PLAY | operator event marker | yes |
| 800.0 |  | logic_analyzer | PB8 | 0 -> 1 (capture 800.0 ms) | yes |
| 850.0 | 578722766 | demo_schedule | MARKER:BT_ACTIVE | operator event marker | yes |
| 850.0 |  | logic_analyzer | PB9 | 0 -> 1 (capture 850.0 ms) | yes |
| 1001.007 | 578722917 | monitor | G0[0] | 04 -> 02 | yes |
| 1001.007 | 578722917 | monitor | G0[2] bit1 | 1 -> 0 | yes |
| 1001.007 | 578722917 | monitor | G1[6] | 01 -> 00 | yes |
| 2800.0 | 578724716 | demo_schedule | MARKER:PAUSE | operator event marker | yes |
| 3100.0 | 578725016 | demo_schedule | MARKER:RCA_ACTIVE | operator event marker | yes |
| 3100.0 |  | logic_analyzer | PB8 | 1 -> 0 (capture 3100.0 ms) | yes |
| 3200.0 |  | logic_analyzer | PB9 | 1 -> 0 (capture 3200.0 ms) | yes |
| 3252.433 | 578725169 | monitor | G0[0] | 02 -> 04 | yes |
| 3252.433 | 578725169 | monitor | G0[2] bit1 | 0 -> 1 | yes |
| 3252.433 | 578725169 | monitor | G1[6] | 00 -> 01 | yes |

## Marker intervals

- RCA_ACTIVE -> PLAY: 600.0 ms
- PLAY -> BT_ACTIVE: 50.0 ms
- BT_ACTIVE -> PAUSE: 1950.0 ms
- PAUSE -> RCA_ACTIVE: 300.0 ms

## Field-change summary

- G0[0] at 1001.007 ms: 04 -> 02
- G0[0] at 3252.433 ms: 02 -> 04
- G0[2] bit1 at 1001.007 ms: 1 -> 0
- G0[2] bit1 at 3252.433 ms: 0 -> 1
- G1[6] at 1001.007 ms: 01 -> 00
- G1[6] at 3252.433 ms: 00 -> 01

## Correlation notes

- Timeline correlates operator markers, tracked G0/G1 fields, and optional PB8/PB9 edges by elapsed time.
- A PB8/PB9 edge before a G0 byte change may exceed poll resolution; do not infer causality from ordering alone.
- Source names remain UNKNOWN until independently verified; marker labels are operator claims.
