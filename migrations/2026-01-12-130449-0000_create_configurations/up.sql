CREATE TABLE configurations (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    label VARCHAR(64) UNIQUE NOT NULL,
    seeder_prompt TEXT NOT NULL,
    writer_prompt TEXT NOT NULL,
    strategy_refiner_prompt TEXT,
    outliner_prompt TEXT,
    humanizer_prompt TEXT,
    repetitions INTEGER NOT NULL DEFAULT 1
);