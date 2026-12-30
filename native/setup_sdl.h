#pragma once

extern _Bool band_setup_active(void);
extern _Bool band_name_editor_open(void);
extern _Bool band_player_settings_back(void);
extern void band_linux_keyboard(_Bool open);
extern _Bool band_profile_visible(void);
extern void band_setup_text(const char *text);
extern _Bool band_control_event(uint16_t key, _Bool pressed);
extern _Bool band_skip_startup_media(void);
extern void band_scroll(float x, float y, int16_t delta);
extern void band_pointer_event(float x, float y, uint32_t event);
_Static_assert(sizeof(((SDL_TextInputEvent *)0)->text) == 32, "SDL text input ABI");

// Own only the changes that setup made to the SDL window.
static int band_setup_input(void) {
    static int active, started_text, previous_cursor;
    const int showing = band_profile_visible();
    if (showing != active) {
        if (showing) {
            started_text = !SDL_IsTextInputActive();
            if (started_text) SDL_StartTextInput();
            previous_cursor = SDL_ShowCursor(SDL_QUERY);
            SDL_ShowCursor(SDL_ENABLE);
        } else {
            if (started_text) SDL_StopTextInput();
            SDL_ShowCursor(previous_cursor);
        }
        active = showing;
    }
    static int editing;
    const int requested = band_name_editor_open();
    if (editing != requested) {
        editing = requested;
        band_linux_keyboard(editing);
    }
    return showing;
}

static int band_setup_event(const SDL_Event *e, SDL_Window *window) {
    (void)window;
    if (e->type == SDL_KEYDOWN && e->key.keysym.sym == SDLK_ESCAPE && !band_setup_active())
        return band_player_settings_back();
    if ((e->type == SDL_KEYDOWN || e->type == SDL_TEXTINPUT) && !band_setup_active())
        return 0;
    if (e->type == SDL_TEXTINPUT) {
        band_setup_text(e->text.text);
        return 1;
    }
    if (e->type == SDL_KEYDOWN && !(e->key.keysym.mod & KMOD_ALT)) {
        uint16_t key;
        switch (e->key.keysym.sym) {
        case SDLK_BACKSPACE: key = 8; break;
        case SDLK_TAB: key = 9; break;
        case SDLK_RETURN: case SDLK_KP_ENTER: key = 13; break;
        case SDLK_ESCAPE: key = 27; break;
        case SDLK_LEFT: key = 37; break;
        case SDLK_UP: key = 38; break;
        case SDLK_RIGHT: key = 39; break;
        case SDLK_DOWN: key = 40; break;
        default: return 0;
        }
        if (!e->key.repeat || key == 8) band_control_event(key, 1);
        return 1;
    }
    return 0;
}

static int band_pointer_input(const SDL_Event *e, SDL_Window *window) {
    if (((e->type == SDL_KEYDOWN && !e->key.repeat &&
          (e->key.keysym.sym == SDLK_RETURN || e->key.keysym.sym == SDLK_KP_ENTER)) ||
         (e->type == SDL_CONTROLLERBUTTONDOWN && e->cbutton.button == SDL_CONTROLLER_BUTTON_START)) &&
        band_skip_startup_media()) return 1;
    if (e->type == SDL_WINDOWEVENT && e->window.event == SDL_WINDOWEVENT_LEAVE)
        band_pointer_event(0, 0, 3);
    if (e->type == SDL_WINDOWEVENT && e->window.event == SDL_WINDOWEVENT_FOCUS_LOST)
        band_pointer_event(0, 0, 4);
    if (window && e->type == SDL_MOUSEWHEEL) {
        int w, h, x, y;
        SDL_GetWindowSize(window, &w, &h);
        SDL_GetMouseState(&x, &y);
        if (w > 0 && h > 0 && x >= 0 && x < w && y >= 0 && y < h) {
            const int sign = e->wheel.direction == SDL_MOUSEWHEEL_FLIPPED ? -1 : 1;
            band_scroll((float)x / w, (float)y / h, (int16_t)(sign * SDL_clamp(e->wheel.y, -120, 120) * 120));
        }
        return 1;
    }
    if (window && (e->type == SDL_MOUSEMOTION ||
        ((e->type == SDL_MOUSEBUTTONDOWN || e->type == SDL_MOUSEBUTTONUP) &&
         e->button.button == SDL_BUTTON_LEFT))) {
        int w, h;
        SDL_GetWindowSize(window, &w, &h);
        const int motion = e->type == SDL_MOUSEMOTION;
        if (w > 0 && h > 0)
            band_pointer_event((float)(motion ? e->motion.x : e->button.x) / w,
                               (float)(motion ? e->motion.y : e->button.y) / h,
                               motion ? 0 : (e->type == SDL_MOUSEBUTTONDOWN ? 1 : 2));
        return 1;
    }
    return 0;
}
