package dev.soulshale.fabric.api;

/** The body of a Fabric mod command registered with {@link Soulshale#registerCommand}. */
@FunctionalInterface
public interface ModCommandHandler {
  CommandResult execute(CommandContext context) throws Exception;
}
