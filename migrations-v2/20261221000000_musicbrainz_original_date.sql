-- The date a match would fill, beside the edition's own (RFC-032 decision 6).
--
-- `release_date` is when the compared edition came out; what reaches the
-- library is when the record first did, its release group's date. A 2011
-- remaster of a 1991 album is a 1991 album, and a review showing the first
-- date alone would hide what accepting it writes. Where MusicBrainz does not say
-- when the record first came out, the edition's date is what would be filled, and
-- what is kept here.
ALTER TABLE musicbrainz_album_decision ADD COLUMN original_release_date TEXT;
