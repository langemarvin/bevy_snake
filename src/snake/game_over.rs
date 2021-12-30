use bevy::{prelude::{Res, State, EventReader, KeyCode, Commands, AssetServer, Component}, input::{keyboard::KeyboardInput, ElementState}};

use super::GameState;

#[derive(Debug, Component, Clone, Default)]
struct Owned;

pub fn setup(
    mut commands: Commands, 
    asset_server: Res<AssetServer>
) {
    
}

pub fn teardown(
    state: Res<State<GameState>>
) {

}