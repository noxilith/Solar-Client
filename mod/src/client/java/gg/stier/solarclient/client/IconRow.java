package gg.stier.solarclient.client;

import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;
import java.util.Map;
import java.util.WeakHashMap;
import net.minecraft.client.gui.components.AbstractWidget;
import net.minecraft.client.gui.components.events.GuiEventListener;
import net.minecraft.client.gui.screens.Screen;

/**
 * Keeps a row of small 20x20 icon buttons evenly spaced and centred, with Solar Client's button last,
 * so buttons other mods add to the same row never overlap ours. Re-run every frame.
 */
public final class IconRow {
	private record Row(AbstractWidget ours, int y) {}

	private static final Map<Screen, Row> ROWS = new WeakHashMap<>();

	private IconRow() {}

	public static void register(Screen screen, AbstractWidget ours, int y) {
		ROWS.put(screen, new Row(ours, y));
	}

	public static void layout(Screen screen, List<? extends GuiEventListener> children) {
		Row row = ROWS.get(screen);
		if (row == null) return;
		List<AbstractWidget> icons = new ArrayList<>();
		for (GuiEventListener child : children) {
			if (child instanceof AbstractWidget w && w != row.ours && w.visible
					&& w.getWidth() == 20 && w.getHeight() == 20 && Math.abs(w.getY() - row.y) <= 1) {
				icons.add(w);
			}
		}
		icons.sort(Comparator.comparingInt(AbstractWidget::getX));
		icons.add(row.ours);
		int total = icons.size() * 20 + (icons.size() - 1) * 4;
		int x = screen.width / 2 - total / 2;
		for (AbstractWidget w : icons) {
			w.setPosition(x, row.y);
			x += 24;
		}
	}
}
