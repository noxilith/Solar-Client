package gg.stier.solarclient.client;

import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.function.BooleanSupplier;
import java.util.function.Consumer;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.input.CharacterEvent;
import net.minecraft.client.input.KeyEvent;
import net.minecraft.client.input.MouseButtonEvent;
import net.minecraft.client.renderer.RenderPipelines;
import net.minecraft.network.chat.Component;
import net.minecraft.resources.Identifier;

/** Solar Client's menu: switch the built-in mods on and off, and the settings. Drawn by hand, in the style of Lunar's. */
public class SolarModsScreen extends Screen implements SolarStyled {
	private static final Identifier SUN = Identifier.fromNamespaceAndPath("solarclient", "textures/gui/solar.png");

	// Tabler icon code points (see the subset in assets/solarclient/font)
	private static final int I_DASHBOARD = 0xF02C;
	private static final int I_GAUGE = 0xEAB1;
	private static final int I_PIN = 0xEAE8;
	private static final int I_WIFI = 0xEB52;
	private static final int I_GEAR = 0xEB20;
	private static final int I_X = 0xEB55;
	private static final int I_SEARCH = 0xEB1C;
	private static final int I_GRID = 0xEDBA;
	private static final int I_SORT = 0xEB5A;
	private static final int I_DRAG = 0xEB89;
	private static final int I_RUN = 0xEC82;

	private static final int GREEN = 0xFF2EA664;
	private static final int RED = 0xFFC9354F;
	private static final int BLUE = 0xFF3B82F6;
	private static final int PANEL = 0xF2101218;
	private static final int LINE = 0xFF2C3039;
	private static final int TEXT = 0xFFFFFFFF;
	private static final int DIM = 0xFFA9AFBD;
	private static final float TRACK = 0.9F;

	private record Mod(String key, String name, int icon, String category, BooleanSupplier get, Consumer<Boolean> set) {}

	private record Rect(int x, int y, int w, int h) {
		boolean has(double mx, double my) {
			return mx >= x && mx < x + w && my >= y && my < y + h;
		}

		float cx() {
			return x + w / 2f;
		}

		float cy() {
			return y + h / 2f;
		}
	}

	private final Screen parent;
	private final List<Mod> mods = new ArrayList<>();
	private int tab; // 0 mods, 1 settings
	private String filter = "ALL";
	private String search = "";
	private boolean searching;

	public SolarModsScreen(Screen parent) {
		super(Component.literal("Solar Client"));
		this.parent = parent;
		SolarConfig c = SolarConfig.get();
		mods.add(new Mod("fps", "FPS", I_GAUGE, "HUD", () -> c.fps, v -> c.fps = v));
		mods.add(new Mod("coords", "Coordinates", I_PIN, "HUD", () -> c.coords, v -> c.coords = v));
		mods.add(new Mod("ping", "Ping", I_WIFI, "HUD", () -> c.ping, v -> c.ping = v));
		mods.add(new Mod("state", "Movement", I_RUN, "HUD", () -> c.state, v -> c.state = v));
	}

	public SolarModsScreen openTab(int t) {
		this.tab = t;
		return this;
	}

	// ---- layout --------------------------------------------------------------------------------

	private Rect panel() {
		int w = Math.min(this.width - 16, 440) & ~1;
		int h = Math.min(this.height - 16, 270) & ~1;
		return new Rect((this.width - w) / 2, (this.height - h) / 2, w, h);
	}

	private boolean hasSidebar() {
		return panel().w >= 330;
	}

	private Rect sidebar() {
		Rect p = panel();
		return new Rect(p.x, p.y + 30, hasSidebar() ? 84 : 0, p.h - 30);
	}

	/** The area right of the sidebar, under the header. */
	private Rect main() {
		Rect p = panel();
		int sb = sidebar().w;
		return new Rect(p.x + sb, p.y + 30, p.w - sb, p.h - 30);
	}

	private Rect tabRect(int i) {
		Rect p = panel();
		return new Rect(p.x + 118 + i * 62, p.y + 7, 58, 16);
	}

	private Rect closeRect() {
		Rect p = panel();
		return new Rect(p.x + p.w - 24, p.y + 7, 16, 16);
	}

	private Rect editLayoutRect() {
		Rect s = sidebar();
		return new Rect(s.x + 8, s.y + s.h - 24, s.w - 16, 16);
	}

	private static final String[] CHIPS = {"ALL", "HUD"};

	private Rect chipRect(int i) {
		Rect m = main();
		int[] widths = {26, 28};
		int x = m.x + 8;
		for (int k = 0; k < i; k++) x += widths[k] + 5;
		return new Rect(x, m.y + 8, widths[i], 14);
	}

	private Rect searchRect() {
		Rect m = main();
		return new Rect(m.x + m.w - 8 - 96, m.y + 8, 96, 14);
	}

	private Rect gridIconRect() {
		Rect s = searchRect();
		return new Rect(s.x - 36, s.y, 14, 14);
	}

	private Rect sortIconRect() {
		Rect s = searchRect();
		return new Rect(s.x - 18, s.y, 14, 14);
	}

	private static final int COLS = 3;
	private static final int GAP = 8;

	private List<Mod> visible() {
		List<Mod> out = new ArrayList<>();
		for (Mod m : mods) {
			if (!filter.equals("ALL") && !m.category.equals(filter)) continue;
			if (!search.isEmpty() && !m.name.toLowerCase(Locale.ROOT).contains(search.toLowerCase(Locale.ROOT))) continue;
			out.add(m);
		}
		return out;
	}

	private Rect cardRect(int i) {
		Rect m = main();
		int cw = (m.w - 16 - GAP * (COLS - 1)) / COLS;
		int ch = Math.min(98, (m.h - 40 - GAP) / 2);
		int col = i % COLS;
		int row = i / COLS;
		return new Rect(m.x + 8 + col * (cw + GAP), m.y + 30 + row * (ch + GAP), cw, ch);
	}

	private Rect cardOptions(Rect c) {
		return new Rect(c.x + 4, c.y + c.h - 4 - 15 - 2 - 15, c.w - 8, 15);
	}

	private Rect cardBackdrop(Rect c) {
		Rect o = cardOptions(c);
		return new Rect(o.x, o.y, o.w / 2, o.h);
	}

	private Rect cardShadow(Rect c) {
		Rect o = cardOptions(c);
		return new Rect(o.x + o.w / 2, o.y, o.w - o.w / 2, o.h);
	}

	private Rect cardToggle(Rect c) {
		return new Rect(c.x + 4, c.y + c.h - 4 - 15, c.w - 8, 15);
	}

	private Rect settingToggle(int i) {
		Rect m = main();
		return new Rect(m.x + m.w - 16 - 72, m.y + 38 + i * 42 + 10, 72, 16);
	}

	// ---- settings rows -------------------------------------------------------------------------

	private record Setting(String name, String help, BooleanSupplier get, Consumer<Boolean> set) {}

	private List<Setting> settings() {
		SolarConfig c = SolarConfig.get();
		return List.of(
				new Setting("Solar panorama", "The Solar Client background on the title screen.",
						() -> c.panorama, v -> {
							c.panorama = v;
							c.save();
							Minecraft.getInstance().reloadResourcePacks();
						}),
				new Setting("FPS color", "FPS text turns yellow, then red, as the frame rate drops.",
						() -> c.fpsColor, v -> c.fpsColor = v),
				new Setting("Ping color", "Ping text turns yellow, then red, as the ping gets worse.",
						() -> c.pingColor, v -> c.pingColor = v),
				new Setting("Main menu changes", "Solar logo, button style, no splash text and the blurred panorama.",
						() -> c.menu, v -> c.menu = v));
	}

	// ---- drawing -------------------------------------------------------------------------------

	private static void outline(GuiGraphicsExtractor g, Rect r, int color) {
		g.fill(r.x, r.y, r.x + r.w, r.y + 1, color);
		g.fill(r.x, r.y + r.h - 1, r.x + r.w, r.y + r.h, color);
		g.fill(r.x, r.y, r.x + 1, r.y + r.h, color);
		g.fill(r.x + r.w - 1, r.y, r.x + r.w, r.y + r.h, color);
	}

	private static void label(GuiGraphicsExtractor g, String s, Rect r, int color, float size) {
		SolarFont.drawCentred(g, s, r.cx(), r.cy(), size, color, TRACK);
	}

	/** A small on/off option: a green or red dot and its name. */
	private static void option(GuiGraphicsExtractor g, Rect r, String name, boolean on) {
		float w = SolarFont.width(name, 5.5F, 0.6F);
		float x = r.cx() - (w + 7) / 2f;
		g.fill(Math.round(x), Math.round(r.cy()) - 2, Math.round(x) + 4, Math.round(r.cy()) + 2, on ? GREEN : RED);
		SolarFont.draw(g, name, x + 7, r.cy() + SolarFont.cap(5.5F) / 2f, 5.5F, TEXT, 0.6F);
	}

	private static void flat(GuiGraphicsExtractor g, Rect r, boolean hover) {
		GlassButton.background(g, r.x, r.y, r.w, r.h, hover, true);
	}

	@Override
	public void extractRenderState(GuiGraphicsExtractor g, int mx, int my, float a) {
		super.extractRenderState(g, mx, my, a);
		Rect p = panel();
		GlassButton.shape(g, p.x, p.y, p.w, p.h, 10);
		g.fill(p.x + 1, p.y + 29, p.x + p.w - 1, p.y + 30, LINE);
		g.blit(RenderPipelines.GUI_TEXTURED, SUN, p.x + 9, p.y + 6, 0.0F, 0.0F, 18, 18, 128, 128, 128, 128);
		SolarFont.draw(g, "SOLAR", p.x + 32, p.y + 15 + SolarFont.cap(9F) / 2f, 9F, TEXT, 0.6F);
		float sw = SolarFont.width("SOLAR", 9F, 0.6F);
		SolarFont.draw(g, "CLIENT", p.x + 32 + sw + 3, p.y + 15 + SolarFont.cap(9F) / 2f, 9F, DIM, 0.6F);
		String[] names = {"MODS", "SETTINGS"};
		for (int i = 0; i < 2; i++) {
			Rect t = tabRect(i);
			flat(g, t, i == tab || t.has(mx, my));
			label(g, names[i], t, i == tab ? TEXT : DIM, 6F);
		}
		Rect close = closeRect();
		flat(g, close, close.has(mx, my));
		SolarFont.icon(g, I_X, close.cx(), close.cy(), 9F, TEXT);

		if (hasSidebar()) drawSidebar(g, mx, my);
		if (tab == 0) drawMods(g, mx, my);
		else drawSettings(g, mx, my);
	}

	private void drawSidebar(GuiGraphicsExtractor g, int mx, int my) {
		Rect s = sidebar();
		g.fill(s.x + s.w, s.y, s.x + s.w + 1, s.y + s.h - 1, LINE);
		// the one profile (profiles are a later thing)
		Rect row = new Rect(s.x + 6, s.y + 8, s.w - 12, 16);
		GlassButton.shape(g, row.x, row.y, row.w, row.h, 80);
		SolarFont.draw(g, "Default", row.x + 6, row.cy() + SolarFont.cap(7F) / 2f, 7F, TEXT);
		Rect e = editLayoutRect();
		GlassButton.shape(g, e.x, e.y, e.w, e.h, e.has(mx, my) ? 51 : 50);
		label(g, "EDIT HUD LAYOUT", e, TEXT, 5.5F);
	}

	private void drawMods(GuiGraphicsExtractor g, int mx, int my) {
		Rect m = main();
		for (int i = 0; i < CHIPS.length; i++) {
			Rect c = chipRect(i);
			boolean on = filter.equals(CHIPS[i]);
			GlassButton.shape(g, c.x, c.y, c.w, c.h, on ? 50 : c.has(mx, my) ? 71 : 70);
			label(g, CHIPS[i], c, TEXT, 6F);
		}
		Rect gi = gridIconRect();
		SolarFont.icon(g, I_GRID, gi.cx(), gi.cy(), 10F, DIM);
		Rect so = sortIconRect();
		SolarFont.icon(g, I_SORT, so.cx(), so.cy(), 10F, DIM);
		Rect s = searchRect();
		GlassButton.shape(g, s.x, s.y, s.w, s.h, searching ? 81 : 80);
		SolarFont.icon(g, I_SEARCH, s.x + 8, s.cy(), 7F, 0xFF7C8294);
		String shown = search.isEmpty() && !searching ? "Search" : search + (searching && (System.currentTimeMillis() / 500) % 2 == 0 ? "|" : "");
		SolarFont.draw(g, shown, s.x + 16, s.cy() + SolarFont.cap(7F) / 2f, 7F, search.isEmpty() ? 0xFF7C8294 : TEXT);

		List<Mod> list = visible();
		for (int i = 0; i < list.size(); i++) {
			Mod mod = list.get(i);
			Rect c = cardRect(i);
			GlassButton.shape(g, c.x, c.y, c.w, c.h, 20);
			Rect o = cardOptions(c);
			SolarFont.icon(g, mod.icon, c.cx(), c.y + (o.y - c.y) * 0.42f, 28F, 0xFFE9ECF3);
			SolarFont.drawCentred(g, mod.name, c.cx(), o.y - 8, 8F, DIM);

			GlassButton.shape(g, o.x, o.y, o.w, o.h, 60);
			g.fill(o.x + o.w / 2, o.y + 2, o.x + o.w / 2 + 1, o.y + o.h - 2, 0xFF14161B);
			Rect bd = cardBackdrop(c);
			Rect sh = cardShadow(c);
			if (bd.has(mx, my)) g.fill(bd.x + 1, bd.y + 1, bd.x + bd.w, bd.y + bd.h - 1, 0x18FFFFFF);
			if (sh.has(mx, my)) g.fill(sh.x + 1, sh.y + 1, sh.x + sh.w - 1, sh.y + sh.h - 1, 0x18FFFFFF);
			option(g, bd, "BACKDROP", SolarConfig.get().backdropOn(mod.key));
			option(g, sh, "SHADOW", SolarConfig.get().shadowOn(mod.key));

			Rect t = cardToggle(c);
			boolean on = mod.get.getAsBoolean();
			GlassButton.shape(g, t.x, t.y, t.w, t.h, (on ? 30 : 40) + (t.has(mx, my) ? 1 : 0));
			label(g, on ? "ENABLED" : "DISABLED", t, TEXT, 6F);
		}
		if (list.isEmpty()) SolarFont.drawCentred(g, "No mods found", m.cx(), m.y + 90, 8F, DIM);
	}

	private void drawSettings(GuiGraphicsExtractor g, int mx, int my) {
		Rect m = main();
		SolarFont.draw(g, "Settings", m.x + 10, m.y + 20, 9F, TEXT);
		List<Setting> list = settings();
		for (int i = 0; i < list.size(); i++) {
			Setting st = list.get(i);
			int y = m.y + 38 + i * 42;
			Rect row = new Rect(m.x + 8, y, m.w - 16, 36);
			GlassButton.shape(g, row.x, row.y, row.w, row.h, 20);
			SolarFont.draw(g, st.name, row.x + 8, y + 13 + SolarFont.cap(8F) / 2f, 8F, TEXT);
			SolarFont.draw(g, st.help, row.x + 8, y + 26 + SolarFont.cap(6.5F) / 2f, 6.5F, DIM);
			Rect t = settingToggle(i);
			boolean on = st.get.getAsBoolean();
			GlassButton.shape(g, t.x, t.y, t.w, t.h, (on ? 30 : 40) + (t.has(mx, my) ? 1 : 0));
			label(g, on ? "ENABLED" : "DISABLED", t, TEXT, 6F);
		}
	}

	// ---- input ---------------------------------------------------------------------------------

	@Override
	public boolean mouseClicked(MouseButtonEvent event, boolean doubleClick) {
		if (event.button() != 1) return false;
		double mx = event.x();
		double my = event.y();
		if (closeRect().has(mx, my)) {
			onClose();
			return true;
		}
		for (int i = 0; i < 2; i++) {
			if (tabRect(i).has(mx, my)) {
				tab = i;
				searching = false;
				return true;
			}
		}
		if (hasSidebar() && editLayoutRect().has(mx, my)) {
			this.minecraft.gui.setScreen(new SolarEditScreen(this));
			return true;
		}
		if (tab == 0) {
			for (int i = 0; i < CHIPS.length; i++) {
				if (chipRect(i).has(mx, my)) {
					filter = CHIPS[i];
					return true;
				}
			}
			searching = searchRect().has(mx, my);
			List<Mod> list = visible();
			for (int i = 0; i < list.size(); i++) {
				Rect c = cardRect(i);
				if (cardToggle(c).has(mx, my)) {
					Mod m = list.get(i);
					m.set.accept(!m.get.getAsBoolean());
					SolarConfig.get().save();
					return true;
				}
				if (cardBackdrop(c).has(mx, my)) {
					Mod m = list.get(i);
					SolarConfig.get().setBackdrop(m.key, !SolarConfig.get().backdropOn(m.key));
					SolarConfig.get().save();
					return true;
				}
				if (cardShadow(c).has(mx, my)) {
					Mod m = list.get(i);
					SolarConfig.get().setShadow(m.key, !SolarConfig.get().shadowOn(m.key));
					SolarConfig.get().save();
					return true;
				}
			}
		} else {
			List<Setting> list = settings();
			for (int i = 0; i < list.size(); i++) {
				if (settingToggle(i).has(mx, my)) {
					Setting st = list.get(i);
					st.set.accept(!st.get.getAsBoolean());
					SolarConfig.get().save();
					return true;
				}
			}
		}
		return true;
	}

	@Override
	public boolean charTyped(CharacterEvent event) {
		if (tab == 0 && searching && search.length() < 24 && event.codepoint() >= 32) {
			search += new String(Character.toChars(event.codepoint()));
			return true;
		}
		return super.charTyped(event);
	}

	@Override
	public boolean keyPressed(KeyEvent event) {
		if (searching && event.key() == 259 && !search.isEmpty()) { // backspace
			search = search.substring(0, search.length() - 1);
			return true;
		}
		if (searching && event.key() == 256) { // escape leaves the search box first
			searching = false;
			return true;
		}
		return super.keyPressed(event);
	}

	@Override
	public void onClose() {
		SolarConfig.get().save();
		this.minecraft.gui.setScreen(this.parent);
	}

	@Override
	public boolean isPauseScreen() {
		return false;
	}
}
