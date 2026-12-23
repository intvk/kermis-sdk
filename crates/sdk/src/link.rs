//! The network's own pages outside the game. A page or a screen names one, never
//! an address: whoever draws it takes the address from here, so that nothing a
//! game says can send a player anywhere else.

/// A page of the network's own, opened in the player's browser.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Link {
    /// The Kermis Discord.
    Discord,
}

impl Link {
    /// Its address without the scheme, to read and to type: a client with
    /// "Web links" off opens none and says nothing about it.
    pub fn address(self) -> &'static str {
        match self {
            // An invite with no end, to the rules channel: if it is ever
            // revoked, players get "invalid invite" until this is changed; its
            // QR code (`tools/draw_pack_art.py`) goes with it.
            Link::Discord => "discord.gg/dHVWq5WEDE",
        }
    }

    /// Its address as a click opens it: the client takes `http` and `https`
    /// alone.
    pub fn url(self) -> String {
        format!("https://{}", self.address())
    }
}
