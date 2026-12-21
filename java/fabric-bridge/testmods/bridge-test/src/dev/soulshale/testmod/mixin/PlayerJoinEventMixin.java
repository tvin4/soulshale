package dev.soulshale.testmod.mixin;

import dev.soulshale.fabric.api.event.PlayerJoinEvent;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

/** Mixes into a bridge (game-side) class: decorates every join/leave message the mods set. */
@Mixin(PlayerJoinEvent.class)
public abstract class PlayerJoinEventMixin {
  @Inject(method = "getJoinMessage", at = @At("RETURN"), cancellable = true)
  private void soulshale$decorateMessage(CallbackInfoReturnable<String> cir) {
    String message = cir.getReturnValue();
    if (message != null && !message.isEmpty()) {
      cir.setReturnValue(message + " [mixin]");
    }
  }
}
