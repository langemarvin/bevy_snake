// Import wasm init bindings
import init from './bevy_snake.js';
// Focus canvas
window.onload = function() {
    document.getElementById('bevy_snake').focus();
}
// Start game
init()
