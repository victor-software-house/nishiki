-- The median speed of each engine, fastest first
WITH ranked AS (
    SELECT
        engine,
        COUNT(*) AS files,
        PERCENTILE_CONT(0.5) WITHIN GROUP (
            ORDER BY mib_per_s
        ) AS warm,
        MIN(fidelity_pct) AS worst
    FROM benchmark_runs
    WHERE corpus_tier IN ('medium', 'large')
    GROUP BY engine
)
SELECT engine, files, ROUND(warm, 1) AS mib_s
FROM ranked
WHERE worst >= 99.9
ORDER BY warm DESC;
