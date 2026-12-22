CREATE TABLE collection_repetitions
(
    collection_id  uuid        PRIMARY KEY REFERENCES collections (id) ON DELETE CASCADE,
    round          INT         NOT NULL,
    next_repeat_on DATE        NOT NULL,
    updated_at     TIMESTAMPTZ NOT NULL
);
CREATE INDEX collection_repetitions_next_idx ON collection_repetitions (next_repeat_on);
