package gg.stier.solarclient.client;

import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.components.Button;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.input.KeyEvent;
import net.minecraft.client.input.MouseButtonEvent;
import net.minecraft.client.renderer.RenderPipelines;
import net.minecraft.network.chat.Component;
import net.minecraft.network.chat.FontDescription;
import net.minecraft.network.chat.Style;
import net.minecraft.resources.Identifier;

/** The HUD editor: drag the boss bar, scoreboard and Solar HUD around; open the Mods screen from the middle. */
public class SolarEditScreen extends Screen implements SolarStyled {
	private static final Identifier SUN = Identifier.fromNamespaceAndPath("solarclient", "textures/gui/solar.png");
	static final Style FONT = Style.EMPTY.withFont(new FontDescription.Resource(Identifier.fromNamespaceAndPath("solarclient", "glass")));

	private final Screen parent;
	private HudElement dragging;
	private HudElement selected;
	private boolean sliding;

	public SolarEditScreen(Screen parent) {
		this(parent, null);
	}

	public SolarEditScreen(Screen parent, HudElement preselected) {
		super(Component.literal("Solar Client"));
		this.parent = parent;
		this.selected = preselected;
	}

	@Override
	protected void init() {
		int cx = this.width / 2;
		int cy = this.height / 2;
		this.addRenderableWidget(Button.builder(Component.literal("Mods"), b -> this.minecraft.gui.setScreen(new SolarModsScreen(this)))
				.bounds(cx - 50, cy + 30, 100, 20).build());
	}

	@Override
	public void onClose() {
		SolarConfig.get().save();
		this.minecraft.gui.setScreen(this.parent);
	}

	private HudElement.Box box(HudElement e) {
		return e.box(this.width, this.height);
	}

	private static final int SNAP = 6;
	private static final int MARGIN = 4;

	private double grabX;
	private double grabY;
	private int guideX = -1;
	private int guideY = -1;

	@Override
	public void extractRenderState(GuiGraphicsExtractor g, int mouseX, int mouseY, float a) {
		super.extractRenderState(g, mouseX, mouseY, a);
		int cx = this.width / 2;
		int cy = this.height / 2;

		// the elements: a real-looking preview of each, outlined; the one being dragged goes on top
		HudElement[] all = HudElement.values();
		for (int pass = 0; pass < 2; pass++) {
			for (HudElement e : all) {
				if ((e == dragging) != (pass == 1)) continue;
				HudElement.Box b = box(e);
				g.pose().pushMatrix();
				g.pose().translate(b.x(), b.y());
				g.pose().scale(e.scale(), e.scale());
				switch (e) {
					case BOSSBAR -> HudPreview.boss(g, this.font, 0, 0);
					case SCOREBOARD -> HudPreview.scoreboard(g, this.font, 0, 0);
					case FPS, COORDS, PING, STATE -> SolarHud.drawPreview(g, e, 0, 0);
				}
				g.pose().popMatrix();
				boolean active = e == dragging || e == selected;
				boolean hover = dragging == null && mouseX >= b.x() && mouseX < b.x() + b.w() && mouseY >= b.y() && mouseY < b.y() + b.h();
				int line = active ? 0xFFFFAB2E : hover ? 0xCCFFFFFF : 0x66FFFFFF;
				int x0 = b.x() - 1;
				int y0 = b.y() - 1;
				int x1 = b.x() + b.w() + 1;
				int y1 = b.y() + b.h() + 1;
				g.fill(x0, y0, x1, y0 + 1, line);
				g.fill(x0, y1 - 1, x1, y1, line);
				g.fill(x0, y0, x0 + 1, y1, line);
				g.fill(x1 - 1, y0, x1, y1, line);
			}
		}

		// snap guides while dragging
		if (dragging != null) {
			if (guideX >= 0) g.fill(guideX, 0, guideX + 1, this.height, 0xAAFFAB2E);
			if (guideY >= 0) g.fill(0, guideY, this.width, guideY + 1, 0xAAFFAB2E);
		}

		drawSlider(g);

		// the middle: logo, name, then the Mods button (a widget)
		g.blit(RenderPipelines.GUI_TEXTURED, SUN, cx - 32, cy - 76, 0.0F, 0.0F, 64, 64, 128, 128, 128, 128);
		SolarFont.drawCentred(g, "Solar Client", cx, cy - 2, 15.0F, 0xFFFFFFFF);
	}

	// ---- sliders for the selected element: scale, and backdrop opacity for the HUD elements ----

	private int slideKind; // 0 scale, 1 backdrop opacity

	private int[] sliderPanel() {
		int h = selected != null && selected.hasBackdrop() ? 46 : 26;
		return new int[] {this.width / 2 - 80, this.height - h - 8, 160, h};
	}

	private int[] sliderTrack(int kind) {
		int[] p = sliderPanel();
		return new int[] {p[0] + 8, p[1] + (kind == 0 ? 17 : 37), p[2] - 16, 3};
	}

	private void drawOneSlider(GuiGraphicsExtractor g, int kind, String name, String value, float frac) {
		int[] p = sliderPanel();
		int labelY = p[1] + (kind == 0 ? 8 : 28);
		SolarFont.draw(g, name, p[0] + 8, labelY + SolarFont.cap(6.5F) / 2f, 6.5F, kind == 0 ? 0xFFFFFFFF : 0xFFB4BAC8);
		SolarFont.draw(g, value, p[0] + p[2] - 8 - SolarFont.width(value, 6.5F), labelY + SolarFont.cap(6.5F) / 2f, 6.5F, 0xFFB4BAC8);
		int[] t = sliderTrack(kind);
		g.fill(t[0], t[1], t[0] + t[2], t[1] + t[3], 0xFF3A3E49);
		int kx = t[0] + Math.round(frac * t[2]);
		g.fill(t[0], t[1], kx, t[1] + t[3], 0xFF3B82F6);
		g.fill(kx - 2, t[1] - 2, kx + 2, t[1] + t[3] + 2, 0xFFFFFFFF);
	}

	private void drawSlider(GuiGraphicsExtractor g) {
		if (selected == null) return;
		int[] p = sliderPanel();
		GlassButton.shape(g, p[0], p[1], p[2], p[3], 20);
		float scale = selected.scale();
		drawOneSlider(g, 0, selected.label + " scale", String.format(java.util.Locale.ROOT, "%.2fx", scale), (scale - 0.5F) / 1.5F);
		if (selected.hasBackdrop()) {
			float op = SolarConfig.get().opacity(selected.key);
			drawOneSlider(g, 1, "Backdrop opacity", Math.round(op * 100) + "%", op);
		}
	}

	private void setSliderFrom(double mouseX) {
		int[] t = sliderTrack(slideKind);
		float frac = (float) Math.max(0, Math.min(1, (mouseX - t[0]) / t[2]));
		if (slideKind == 0) {
			float v = 0.5F + frac * 1.5F;
			v = Math.round(v * 20f) / 20f; // steps of 0.05
			if (Math.abs(v - 1.0F) < 0.04F) v = 1.0F;
			SolarConfig.get().setScale(selected.key, v);
		} else {
			SolarConfig.get().setOpacity(selected.key, Math.round(frac * 20f) / 20f); // steps of 5%
		}
	}

	@Override
	public boolean mouseClicked(MouseButtonEvent event, boolean doubleClick) {
		if (selected != null && event.button() == 1) {
			int[] p = sliderPanel();
			if (event.x() >= p[0] && event.x() < p[0] + p[2] && event.y() >= p[1] && event.y() < p[1] + p[3]) {
				sliding = true;
				slideKind = selected.hasBackdrop() && event.y() >= p[1] + 26 ? 1 : 0;
				setSliderFrom(event.x());
				return true;
			}
		}
		if (super.mouseClicked(event, doubleClick)) return true;
		if (event.button() != 1) return false; // 26.3: the primary (left) button is 1
		HudElement[] all = HudElement.values();
		for (int i = all.length - 1; i >= 0; i--) {
			HudElement e = all[i];
			HudElement.Box b = box(e);
			if (event.x() >= b.x() && event.x() < b.x() + b.w() && event.y() >= b.y() && event.y() < b.y() + b.h()) {
				dragging = e;
				selected = e;
				grabX = event.x() - b.x();
				grabY = event.y() - b.y();
				guideX = guideY = -1;
				return true;
			}
		}
		return false;
	}

	/** Pulls v to the nearest target within SNAP; returns {value, guideCoordinate} (guide -1 when nothing snapped). */
	private static int[] snap(int v, int[][] targets) {
		int best = SNAP + 1;
		int[] out = {v, -1};
		for (int[] t : targets) {
			int d = Math.abs(v - t[0]);
			if (d < best) {
				best = d;
				out = new int[] {t[0], t[1]};
			}
		}
		return out;
	}

	@Override
	public boolean mouseDragged(MouseButtonEvent event, double dx, double dy) {
		if (sliding) {
			setSliderFrom(event.x());
			return true;
		}
		if (dragging == null) return super.mouseDragged(event, dx, dy);
		HudElement.Box cur = box(dragging);
		int w = cur.w();
		int h = cur.h();
		int rawX = (int) Math.round(event.x() - grabX);
		int rawY = (int) Math.round(event.y() - grabY);

		// snap points: {box position, where to draw the guide line}
		java.util.List<int[]> xs = new java.util.ArrayList<>();
		java.util.List<int[]> ys = new java.util.ArrayList<>();
		xs.add(new int[] {0, 0});
		xs.add(new int[] {MARGIN, MARGIN});
		xs.add(new int[] {this.width - w, this.width - 1});
		xs.add(new int[] {this.width - w - MARGIN, this.width - MARGIN - 1});
		xs.add(new int[] {(this.width - w) / 2, this.width / 2});
		ys.add(new int[] {0, 0});
		ys.add(new int[] {MARGIN, MARGIN});
		ys.add(new int[] {this.height - h, this.height - 1});
		ys.add(new int[] {this.height - h - MARGIN, this.height - MARGIN - 1});
		ys.add(new int[] {(this.height - h) / 2, this.height / 2});
		for (HudElement o : HudElement.values()) {
			if (o == dragging) continue;
			HudElement.Box ob = box(o);
			xs.add(new int[] {ob.x(), ob.x()});
			xs.add(new int[] {ob.x() + ob.w() - w, ob.x() + ob.w()});
			xs.add(new int[] {ob.x() + (ob.w() - w) / 2, ob.x() + ob.w() / 2});
			xs.add(new int[] {ob.x() + ob.w() + MARGIN, ob.x() + ob.w() + MARGIN});
			xs.add(new int[] {ob.x() - w - MARGIN, ob.x() - MARGIN});
			ys.add(new int[] {ob.y(), ob.y()});
			ys.add(new int[] {ob.y() + ob.h() - h, ob.y() + ob.h()});
			ys.add(new int[] {ob.y() + (ob.h() - h) / 2, ob.y() + ob.h() / 2});
			ys.add(new int[] {ob.y() + ob.h() + MARGIN, ob.y() + ob.h() + MARGIN});
			ys.add(new int[] {ob.y() - h - MARGIN, ob.y() - MARGIN});
		}
		int[] sx = snap(rawX, xs.toArray(new int[0][]));
		int[] sy = snap(rawY, ys.toArray(new int[0][]));
		guideX = sx[1];
		guideY = sy[1];

		int nx = Math.max(0, Math.min(this.width - w, sx[0]));
		int ny = Math.max(0, Math.min(this.height - h, sy[0]));
		HudElement.Box base = dragging.base(this.width, this.height);
		int[] off = dragging.offset();
		off[0] = nx - dragging.anchorX(this.width, this.height);
		off[1] = ny - base.y();
		return true;
	}

	@Override
	public boolean mouseReleased(MouseButtonEvent event) {
		if (sliding) {
			sliding = false;
			SolarConfig.get().save();
			return true;
		}
		if (dragging != null) {
			dragging = null;
			guideX = guideY = -1;
			SolarConfig.get().save();
			return true;
		}
		return super.mouseReleased(event);
	}

	@Override
	public boolean keyPressed(KeyEvent event) {
		// Right Shift closes it again, like it opened it
		if (event.key() == 344) {
			this.onClose();
			return true;
		}
		return super.keyPressed(event);
	}

	@Override
	public boolean isPauseScreen() {
		return false;
	}
}
