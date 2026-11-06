-- Keep bounded retention independent of the number of conversations served.
CREATE INDEX attendant_meta_jobs_created ON attendant_meta_jobs(created);
CREATE INDEX attendant_meta_replies_created ON attendant_meta_replies(created);
