package gg.stier.solarclient.client.mixin;

import gg.stier.solarclient.client.SolarEditScreen;
import net.minecraft.client.KeyboardHandler;
import net.minecraft.client.Minecraft;
import net.minecraft.client.input.KeyEvent;
import org.spongepowered.asm.mixin.Final;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Shadow;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** Right Shift opens the Solar Client editor while playing. */
@Mixin(KeyboardHandler.class)
public abstract class KeyboardHandlerMixin {
	@Shadow
	@Final
	private Minecraft minecraft;

	@Inject(method = "keyPress", at = @At("HEAD"))
	private void solarclient$openEditor(long handle, int action, KeyEvent event, CallbackInfo ci) {
		if (action == 1 && event.key() == 344 && this.minecraft.level != null && this.minecraft.gui.screen() == null) {
			this.minecraft.gui.setScreen(new SolarEditScreen(null));
		}
	}
}
