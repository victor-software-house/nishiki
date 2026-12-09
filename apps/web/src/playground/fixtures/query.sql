WITH ranked AS (
    SELECT
        engine,
        COUNT(*) AS files,
        PERCENTILE_CONT(0.5) WITHIN GROUP (ORDER BY mib_per_s) AS warm_mib_s,
        PERCENTILE_CONT(0.5) WITHIN GROUP (ORDER BY setup_ms + first_ms) AS cold_ms,
        MIN(fidelity_pct) AS worst_fidelity
    FROM benchmark_runs
    WHERE corpus_tier IN ('medium', 'large')
    GROUP BY engine
)
SELECT engine, files, ROUND(warm_mib_s, 1) AS mib_s, ROUND(cold_ms, 2) AS cold_ms
FROM ranked
WHERE worst_fidelity >= 99.9
ORDER BY warm_mib_s DESC;
