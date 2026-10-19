-- Include the configurable commercial attendant in every Basic version,
-- preserving existing subscriptions, limits, and other module entitlements.
INSERT INTO core_plan_modules(plan_key,version,module_key)
SELECT plan_key,version,'commercial-attendant'
FROM core_plan_versions
WHERE plan_key='basic'
ON CONFLICT(plan_key,version,module_key) DO NOTHING;
