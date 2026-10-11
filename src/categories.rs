use schemars::JsonSchema;
use serde::Serialize;

/// A top-level (L1) category; pass `id` as a query's `category_id`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Category {
    pub id: u32,
    pub name: &'static str,
}

// IDs from the Marktplaats public API (GET /v1/categories); 2dehands uses the same tree.
pub const CATEGORIES: &[Category] = &[
    Category { id: 1, name: "Antiek en Kunst" },
    Category { id: 31, name: "Audio, Tv en Foto" },
    Category { id: 91, name: "Auto's" },
    Category { id: 2600, name: "Auto-onderdelen" },
    Category { id: 48, name: "Auto diversen" },
    Category { id: 201, name: "Boeken" },
    Category { id: 289, name: "Caravans en Kamperen" },
    Category { id: 1744, name: "Cd's en Dvd's" },
    Category { id: 322, name: "Computers en Software" },
    Category { id: 378, name: "Contacten en Berichten" },
    Category { id: 1098, name: "Diensten en Vakmensen" },
    Category { id: 395, name: "Dieren en Toebehoren" },
    Category { id: 239, name: "Doe-het-zelf en Verbouw" },
    Category { id: 445, name: "Fietsen en Brommers" },
    Category { id: 1099, name: "Hobby en Vrije tijd" },
    Category { id: 504, name: "Huis en Inrichting" },
    Category { id: 1032, name: "Huizen en Kamers" },
    Category { id: 565, name: "Kinderen en Baby's" },
    Category { id: 621, name: "Kleding | Dames" },
    Category { id: 1776, name: "Kleding | Heren" },
    Category { id: 678, name: "Motoren" },
    Category { id: 728, name: "Muziek en Instrumenten" },
    Category { id: 1784, name: "Postzegels en Munten" },
    Category { id: 1826, name: "Sieraden, Tassen en Uiterlijk" },
    Category { id: 356, name: "Spelcomputers en Games" },
    Category { id: 784, name: "Sport en Fitness" },
    Category { id: 820, name: "Telecommunicatie" },
    Category { id: 1984, name: "Tickets en Kaartjes" },
    Category { id: 1847, name: "Tuin en Terras" },
    Category { id: 167, name: "Vacatures" },
    Category { id: 856, name: "Vakantie" },
    Category { id: 895, name: "Verzamelen" },
    Category { id: 976, name: "Watersport en Boten" },
    Category { id: 537, name: "Witgoed en Apparatuur" },
    Category { id: 1085, name: "Zakelijke goederen" },
    Category { id: 428, name: "Diversen" },
];
