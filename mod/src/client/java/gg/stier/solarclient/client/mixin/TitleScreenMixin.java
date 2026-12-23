package gg.stier.solarclient.client.mixin;

import gg.stier.solarclient.client.SolarEditScreen;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.components.AbstractWidget;
import net.minecraft.client.gui.components.SpriteIconButton;
import net.minecraft.client.gui.components.events.GuiEventListener;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.gui.screens.TitleScreen;
import net.minecraft.network.chat.Component;
import net.minecraft.resources.Identifier;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Unique;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/**
 * Adds a Solar Client button to the row of small icon buttons (friends, language, accessibility, and
 * whatever other mods add there). The row is laid out again every frame, so buttons that other mods
 * add later never overlap ours.
 */
@Mixin(value = TitleScreen.class, priority = 2000)
public abstract class TitleScreenMixin extends Screen {
	@Unique
	private SpriteIconButton solarclient$button;
	@Unique
	private int solarclient$rowY = -1;

	private TitleScreenMixin() {
		super(Component.empty());
	}

	@Inject(method = "init", at = @At("TAIL"))
	private void solarclient$addButton(CallbackInfo ci) {
		this.solarclient$button = null;
		this.solarclient$rowY = -1;
		for (GuiEventListener child : this.children()) {
			if (child instanceof SpriteIconButton b && b.getWidth() == 20 && b.getHeight() == 20) {
				this.solarclient$rowY = b.getY();
				break;
			}
		}
		if (this.solarclient$rowY < 0) return;

		SpriteIconButton solar = SpriteIconButton.builder(
						Component.literal("Solar Client"),
						button -> this.minecraft.gui.setScreen(new SolarEditScreen(this)),
						true)
				.size(20, 20)
				.sprite(Identifier.fromNamespaceAndPath("solarclient", "logo"), 14, 14)
				.tooltip(Component.literal("Solar Client"))
				.build();
		this.addRenderableWidget(solar);
		this.solarclient$button = solar;
	}

	@Inject(method = "extractRenderState", at = @At("HEAD"))
	private void solarclient$layoutRow(GuiGraphicsExtractor graphics, int mouseX, int mouseY, float a, CallbackInfo ci) {
		if (this.solarclient$button == null) return;
		List<AbstractWidget> row = new ArrayList<>();
		for (GuiEventListener child : this.children()) {
			if (child instanceof AbstractWidget w && w != this.solarclient$button && w.visible
					&& w.getWidth() == 20 && w.getHeight() == 20 && Math.abs(w.getY() - this.solarclient$rowY) <= 1) {
				row.add(w);
			}
		}
		row.sort(Comparator.comparingInt(AbstractWidget::getX));
		row.add(this.solarclient$button);
		int total = row.size() * 20 + (row.size() - 1) * 4;
		int x = this.width / 2 - total / 2;
		for (AbstractWidget w : row) {
			w.setPosition(x, this.solarclient$rowY);
			x += 24;
		}
	}
}
