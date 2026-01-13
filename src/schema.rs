// @generated automatically by Diesel CLI.

diesel::table! {
    clusters (id) {
        id -> Uuid,
        configuration_id -> Uuid,
        content -> Jsonb,
        created_at -> Timestamptz,
    }
}

diesel::table! {
    configurations (id) {
        id -> Uuid,
        #[max_length = 64]
        label -> Varchar,
        seeder_prompt -> Text,
        writer_prompt -> Text,
        strategy_refiner_prompt -> Nullable<Text>,
        outliner_prompt -> Nullable<Text>,
        humanizer_prompt -> Nullable<Text>,
        repetitions -> Int4,
    }
}

diesel::table! {
    responses (id) {
        id -> Uuid,
        cluster_id -> Uuid,
        text -> Text,
        created_at -> Timestamptz,
    }
}

diesel::joinable!(clusters -> configurations (configuration_id));
diesel::joinable!(responses -> clusters (cluster_id));

diesel::allow_tables_to_appear_in_same_query!(clusters, configurations, responses,);
