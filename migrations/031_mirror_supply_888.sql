-- Mirror supply was updated from the original 3,456-seat sojourn cap to 888.
-- Keep this as a forward migration; never edit already-applied migrations.
UPDATE sojourn_state
SET max_supply = 888
WHERE id = 1;
