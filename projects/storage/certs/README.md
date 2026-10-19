# Supabase database CA

`supabase-prod-ca-2021.crt` is the public Supabase Root 2021 CA, downloaded over
HTTPS from Supabase's distribution endpoint:

https://supabase-downloads.s3-ap-southeast-1.amazonaws.com/prod/ssl/prod-ca-2021.crt

SHA-256 of the PEM file:
`700723581420dd1ac98fd7e9ac529f0ef210eadcaf87fc868a3ad7d114c2f3b7`

This is a public trust certificate, not a private key or credential. It is added
to the TLS client's trust roots alongside the system roots. Hostname and
certificate verification remain enabled. Update this asset when Supabase
rotates its database CA. See https://supabase.com/docs/guides/platform/ssl-enforcement.
