CREATE TABLE collections
(
    id        uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    parent_id uuid,
    name       VARCHAR(255) NOT NULL,
    sort_order INT          NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ  NOT NULL,
    updated_at TIMESTAMPTZ  NOT NULL
);
CREATE INDEX collections_parent_sort_idx ON collections (parent_id, sort_order);

CREATE TABLE cards
(
    id            uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    collection_id uuid NOT NULL REFERENCES collections (id) ON DELETE CASCADE,
    question_text TEXT        NOT NULL DEFAULT '',
    answer_text   TEXT        NOT NULL DEFAULT '',
    sort_order    INT         NOT NULL DEFAULT 0,
    created_at    TIMESTAMPTZ NOT NULL,
    updated_at    TIMESTAMPTZ NOT NULL
);
CREATE INDEX cards_collection_sort_idx ON cards (collection_id, sort_order);

CREATE TABLE card_resource_links
(
    card_id     uuid NOT NULL REFERENCES cards (id) ON DELETE CASCADE,
    resource_id uuid NOT NULL,
    source      VARCHAR(20) NOT NULL,
    link_order  INT         NOT NULL
);

CREATE TABLE assets
(
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    s3_key      VARCHAR(255) NOT NULL,
    filename    VARCHAR(255) NOT NULL,
    extension   VARCHAR(50)  NOT NULL,
    alt         VARCHAR(255),
    description TEXT
);

CREATE TABLE embeds
(
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    title       VARCHAR(255) NOT NULL,
    language    VARCHAR(50),
    code        TEXT         NOT NULL,
    description TEXT
);
