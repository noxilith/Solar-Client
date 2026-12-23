package gg.stier.solarclient.client;

import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.function.BooleanSupplier;
import java.util.function.Consumer;
import java.util.function.DoubleConsumer;
import java.util.function.DoubleSupplier;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.input.KeyEvent;
import net.minecraft.client.input.MouseButtonEvent;
import net.minecraft.network.chat.Component;

/** One mod's own settings: scale, backdrop, shadow, colour. Drawn by hand, like the main Solar menu. */
public class SolarModOptionsScreen extends Screen implements SolarStyled {
	private static final int GREEN = 0xFF2EA664;
	private static final int TEXT = 0xFFFFFFFF;
	private static final int DIM = 0xFFA9AFBD;
	private static final int I_X = 0xEB55;
	private static final float TRACK = 0.9F;

	private static final class Row {
		final String name;
		final String help;
		BooleanSupplier on; // toggle rows
		Consumer<Boolean> setOn;
		DoubleSupplier value; // slider rows
		DoubleConsumer setValue;
		double min;
		double max;
		double step;
		java.util.function.DoubleFunction<String> format;
		boolean snapOne;

		Row(String name, String help) {
			this.name = name;
			this.help = help;
		}

		boolean slider() {
			return value != null;
		}
	}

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
	private final HudElement element;
	private final String title;
	private final int icon;
	private final List<Row> rows = new ArrayList<>();
	private int sliding = -1;

	public SolarModOptionsScreen(Screen parent, HudElement element, String title, int icon) {
		super(Component.literal(title));
		this.parent = parent;
		this.element = element;
		this.title = title;
		this.icon = icon;
		SolarConfig c = SolarConfig.get();
		String k = element.key;

		Row scale = new Row("Scale", "Size of the element.");
		scale.value = () -> c.scale(k);
		scale.setValue = v -> c.setScale(k, (float) v);
		scale.min = 0.5;
		scale.max = 2.0;
		scale.step = 0.05;
		scale.snapOne = true;
		scale.format = v -> String.format(Locale.ROOT, "%.2fx", v);
		rows.add(scale);

		Row backdrop = new Row("Backdrop", "A dark grey box behind the text.");
		backdrop.on = () -> c.backdropOn(k);
		backdrop.setOn = v -> c.setBackdrop(k, v);
		rows.add(backdrop);

		Row opacity = new Row("Backdrop opacity", "How see-through the backdrop is.");
		opacity.value = () -> c.opacity(k);
		opacity.setValue = v -> c.setOpacity(k, (float) v);
		opacity.min = 0;
		opacity.max = 1;
		opacity.step = 0.05;
		opacity.format = v -> Math.round(v * 100) + "%";
		rows.add(opacity);

		Row shadow = new Row("Text shadow", "A shadow behind the letters.");
		shadow.on = () -> c.shadowOn(k);
		shadow.setOn = v -> c.setShadow(k, v);
		rows.add(shadow);

		if (element == HudElement.FPS || element == HudElement.PING) {
			Row color = new Row("Color mode", element == HudElement.FPS
					? "Turns yellow, then red, as the frame rate drops."
					: "Turns yellow, then red, as the ping gets worse.");
			color.on = element == HudElement.FPS ? () -> c.fpsColor : () -> c.pingColor;
			color.setOn = element == HudElement.FPS ? v -> c.fpsColor = v : v -> c.pingColor = v;
			rows.add(color);
		}
	}

	// ---- layout --------------------------------------------------------------------------------

	private static final int ROW_H = 30;
	private static final int ROW_GAP = 6;

	private Rect panel() {
		int w = Math.min(this.width - 16, 300) & ~1;
		int h = Math.min(this.height - 16, 30 + 10 + rows.size() * (ROW_H + ROW_GAP) + 34) & ~1;
		return new Rect((this.width - w) / 2, (this.height - h) / 2, w, h);
	}

	private Rect rowRect(int i) {
		Rect p = panel();
		return new Rect(p.x + 10, p.y + 38 + i * (ROW_H + ROW_GAP), p.w - 20, ROW_H);
	}

	private Rect control(int i) {
		Rect r = rowRect(i);
		return rows.get(i).slider() ? new Rect(r.x + r.w - 8 - 96, r.y + 6, 96, 18) : new Rect(r.x + r.w - 8 - 70, r.y + 7, 70, 16);
	}

	private Rect track(int i) {
		Rect c = control(i);
		return new Rect(c.x, c.y + 11, c.w, 3);
	}

	private Rect closeRect() {
		Rect p = panel();
		return new Rect(p.x + p.w - 24, p.y + 7, 16, 16);
	}

	private Rect positionRect() {
		Rect p = panel();
		return new Rect(p.x + 10, p.y + p.h - 26, p.w - 20, 16);
	}

	// ---- drawing -------------------------------------------------------------------------------

	private static void label(GuiGraphicsExtractor g, String s, Rect r, int color, float size) {
		SolarFont.drawCentred(g, s, r.cx(), r.cy(), size, color, TRACK);
	}

	@Override
	public void extractRenderState(GuiGraphicsExtractor g, int mx, int my, float a) {
		super.extractRenderState(g, mx, my, a);
		Rect p = panel();
		GlassButton.shape(g, p.x, p.y, p.w, p.h, 10);
		g.fill(p.x + 1, p.y + 29, p.x + p.w - 1, p.y + 30, 0xFF2C3039);
		SolarFont.icon(g, icon, p.x + 18, p.y + 15, 12F, 0xFFE9ECF3);
		SolarFont.draw(g, title.toUpperCase(Locale.ROOT), p.x + 32, p.y + 15 + SolarFont.cap(8.5F) / 2f, 8.5F, TEXT, 0.6F);
		float w = SolarFont.width(title.toUpperCase(Locale.ROOT), 8.5F, 0.6F);
		SolarFont.draw(g, "SETTINGS", p.x + 32 + w + 4, p.y + 15 + SolarFont.cap(8.5F) / 2f, 8.5F, DIM, 0.6F);
		Rect close = closeRect();
		GlassButton.background(g, close.x, close.y, close.w, close.h, close.has(mx, my), true);
		SolarFont.icon(g, I_X, close.cx(), close.cy(), 9F, TEXT);

		for (int i = 0; i < rows.size(); i++) {
			Row row = rows.get(i);
			Rect r = rowRect(i);
			GlassButton.shape(g, r.x, r.y, r.w, r.h, 20);
			SolarFont.draw(g, row.name, r.x + 8, r.y + 11 + SolarFont.cap(8F) / 2f, 8F, TEXT);
			SolarFont.draw(g, row.help, r.x + 8, r.y + 23 + SolarFont.cap(6F) / 2f, 6F, DIM);
			Rect c = control(i);
			if (row.slider()) {
				double v = row.value.getAsDouble();
				float frac = (float) ((v - row.min) / (row.max - row.min));
				String text = row.format.apply(v);
				SolarFont.draw(g, text, c.x + c.w - SolarFont.width(text, 6.5F), c.y + 4 + SolarFont.cap(6.5F) / 2f, 6.5F, DIM);
				Rect t = track(i);
				g.fill(t.x, t.y, t.x + t.w, t.y + t.h, 0xFF3A3E49);
				int kx = t.x + Math.round(frac * t.w);
				g.fill(t.x, t.y, kx, t.y + t.h, 0xFF3B82F6);
				g.fill(kx - 2, t.y - 2, kx + 2, t.y + t.h + 2, 0xFFFFFFFF);
			} else {
				boolean on = row.on.getAsBoolean();
				GlassButton.shape(g, c.x, c.y, c.w, c.h, (on ? 30 : 40) + (c.has(mx, my) ? 1 : 0));
				label(g, on ? "ENABLED" : "DISABLED", c, TEXT, 6F);
			}
		}
		Rect pos = positionRect();
		GlassButton.shape(g, pos.x, pos.y, pos.w, pos.h, pos.has(mx, my) ? 51 : 50);
		label(g, "EDIT POSITION IN THE HUD EDITOR", pos, TEXT, 5.5F);
	}

	// ---- input ---------------------------------------------------------------------------------

	private void setFrom(int i, double mouseX) {
		Row row = rows.get(i);
		Rect t = track(i);
		double frac = Math.max(0, Math.min(1, (mouseX - t.x) / t.w));
		double v = row.min + frac * (row.max - row.min);
		v = Math.round(v / row.step) * row.step;
		if (row.snapOne && Math.abs(v - 1.0) < 0.04) v = 1.0;
		row.setValue.accept(v);
	}

	@Override
	public boolean mouseClicked(MouseButtonEvent event, boolean doubleClick) {
		if (event.button() != 1) return false;
		double mx = event.x();
		double my = event.y();
		if (closeRect().has(mx, my)) {
			onClose();
			return true;
		}
		if (positionRect().has(mx, my)) {
			this.minecraft.gui.setScreen(new SolarEditScreen(this, element));
			return true;
		}
		for (int i = 0; i < rows.size(); i++) {
			Row row = rows.get(i);
			Rect c = control(i);
			if (!c.has(mx, my)) continue;
			if (row.slider()) {
				sliding = i;
				setFrom(i, mx);
			} else {
				row.setOn.accept(!row.on.getAsBoolean());
				SolarConfig.get().save();
			}
			return true;
		}
		return true;
	}

	@Override
	public boolean mouseDragged(MouseButtonEvent event, double dx, double dy) {
		if (sliding >= 0) {
			setFrom(sliding, event.x());
			return true;
		}
		return super.mouseDragged(event, dx, dy);
	}

	@Override
	public boolean mouseReleased(MouseButtonEvent event) {
		if (sliding >= 0) {
			sliding = -1;
			SolarConfig.get().save();
			return true;
		}
		return super.mouseReleased(event);
	}

	@Override
	public boolean keyPressed(KeyEvent event) {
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
