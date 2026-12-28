package dev.soulshale.client.mixin;

import net.minecraft.network.protocol.configuration.ClientConfigurationPacketListener;
import net.neoforged.fml.config.ConfigTracker;
import net.neoforged.neoforge.common.extensions.ICommonPacketListener;
import net.neoforged.neoforge.network.connection.ConnectionType;
import net.neoforged.neoforge.network.filters.NetworkFilters;
import net.neoforged.neoforge.network.registration.ChannelAttributes;
import net.neoforged.neoforge.network.registration.NetworkPayloadSetup;
import net.neoforged.neoforge.network.registration.NetworkRegistry;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/**
 * Lets a NeoForge client with mods (for example Create) connect to Soulshale's native server,
 * which speaks the vanilla 1.21.1 protocol plus vanilla registry ids instead of NeoForge's
 * modded-network negotiation. The connection is marked as OTHER with an empty payload setup,
 * the same state NeoForge uses for a vanilla server after its own negotiation succeeded, and
 * the vanilla-server setup steps that do not need NeoForge packets on the wire run: default
 * server configs are loaded and the packet filters are installed.
 *
 * <p>This is provisional until Soulshale's native server emulates NeoForge's configuration
 * negotiation itself; with this bridge a NeoForge client can join and interact with the
 * vanilla-protocol world. Dynamic block/item ids still need the official NeoForge registry
 * remapping on the server to render modded blocks and items.
 */
@Mixin(value = NetworkRegistry.class, remap = false)
public abstract class NetworkRegistryMixin {
  @Inject(
      method = "initializeOtherConnection(Lnet/minecraft/network/protocol/configuration/ClientConfigurationPacketListener;)V",
      at = @At("HEAD"),
      cancellable = true,
      remap = false)
  private static void soulshale$acceptVanillaProtocolServer(
      ClientConfigurationPacketListener listener, CallbackInfo ci) {
    var connection = ((ICommonPacketListener) listener).getConnection();
    ChannelAttributes.setPayloadSetup(connection, NetworkPayloadSetup.empty());
    ChannelAttributes.setConnectionType(connection, ConnectionType.OTHER);
    ConfigTracker.INSTANCE.loadDefaultServerConfigs();
    NetworkFilters.injectIfNecessary(connection);
    ci.cancel();
  }
}
