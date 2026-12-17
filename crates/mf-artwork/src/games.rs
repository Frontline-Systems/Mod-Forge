/// How one supported game is looked up at each provider. Add a row to support another game.
pub struct GameArt {
    pub game_id: &'static str,
    pub steam_app: Option<u32>,
    /// Name used for a SteamGridDB search.
    pub sgdb_name: &'static str,
    /// Search SteamGridDB by name rather than by Steam app id. Needed where one Steam app covers
    /// several editions, so each edition can get its own artwork.
    pub sgdb_by_name: bool,
}

const GAMES: [GameArt; 4] = [
    // GTA V Legacy and Enhanced share one Steam app id, so the Steam CDN gives both the same
    // artwork. SteamGridDB is searched by edition name so each edition can differ.
    GameArt { game_id: "gta5-legacy", steam_app: Some(271590), sgdb_name: "Grand Theft Auto V", sgdb_by_name: false },
    GameArt { game_id: "gta5-enhanced", steam_app: Some(271590), sgdb_name: "Grand Theft Auto V Enhanced", sgdb_by_name: true },
    GameArt { game_id: "rdr2", steam_app: Some(1174180), sgdb_name: "Red Dead Redemption 2", sgdb_by_name: false },
    GameArt { game_id: "fivem", steam_app: None, sgdb_name: "FiveM", sgdb_by_name: true },
];

pub fn lookup(game_id: &str) -> Option<&'static GameArt> {
    GAMES.iter().find(|g| g.game_id == game_id)
}
