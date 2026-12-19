#nullable enable

using System;
using System.Collections.Concurrent;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.IO.Pipes;
using System.Runtime.InteropServices;
using System.Security.AccessControl;
using System.Security.Principal;
using System.Text;
using System.Text.Json;
using System.Threading;
using System.Threading.Tasks;
using HIDMaestro;

namespace R2pGamepad;

internal static class Program
{
    private const string ProfileId = "xbox-360-wired";

    private static readonly SemaphoreSlim WriteLock = new(1, 1);
    private static readonly ConcurrentQueue<Dictionary<string, object?>> RumbleQueue = new();
    private static Stream? _pipe;

    [DllImport("xinput1_4.dll", EntryPoint = "XInputGetState")]
    private static extern uint XInputGetState(uint dwUserIndex, out XInputState pState);

    [StructLayout(LayoutKind.Sequential)]
    private struct XInputState
    {
        public uint PacketNumber;
        public XInputGamepad Gamepad;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct XInputGamepad
    {
        public ushort Buttons;
        public byte LeftTrigger;
        public byte RightTrigger;
        public short ThumbLX;
        public short ThumbLY;
        public short ThumbRX;
        public short ThumbRY;
    }

    private sealed class PadEntry
    {
        public required HMController Controller { get; init; }
        public required Dictionary<HMAxis, float> Axes { get; init; }
        public required HMAxis LeftX { get; init; }
        public required HMAxis LeftY { get; init; }
        public required HMAxis RightX { get; init; }
        public required HMAxis RightY { get; init; }
        public required HMAxis LeftTrigger { get; init; }
        public required HMAxis RightTrigger { get; init; }
        public float LastLeftRumble { get; set; } = -1f;
        public float LastRightRumble { get; set; } = -1f;
    }

    private static async Task<int> Main(string[] args)
    {
        var pipeName = ParsePipeName(args);
        if (pipeName is null)
        {
            Log("missing --pipe argument");
            return 2;
        }
        try
        {
            using var pipe = CreatePipe(pipeName);
            pipe.WaitForConnection();
            using var reader = new StreamReader(pipe, Encoding.UTF8, false, 4096, leaveOpen: true);
            _pipe = pipe;
            using var context = new HMContext();
            context.LoadDefaultProfiles();
            var profile = context.GetProfile(ProfileId)
                ?? throw new InvalidOperationException($"HIDMaestro profile '{ProfileId}' is unavailable");
            var pads = new Dictionary<int, PadEntry>();
            var physicalMask = ReadPhysicalMask();
            await SendEventAsync(new Dictionary<string, object?>
            {
                ["event"] = "hello",
                ["physical_mask"] = physicalMask,
                ["profile"] = ProfileId,
            });
            Log($"helper ready physical_mask={physicalMask}");

            var driverInstalled = false;
            var readTask = reader.ReadLineAsync();
            while (true)
            {
                while (RumbleQueue.TryDequeue(out var rumble))
                {
                    await SendEventAsync(rumble);
                }
                var completed = await Task.WhenAny(readTask, Task.Delay(10));
                if (completed != readTask)
                {
                    continue;
                }
                string? line;
                try
                {
                    line = await readTask;
                }
                catch (Exception error)
                {
                    Log($"read error: {error.Message}");
                    break;
                }
                if (line is null)
                {
                    break;
                }
                readTask = reader.ReadLineAsync();
                if (string.IsNullOrWhiteSpace(line))
                {
                    continue;
                }
                try
                {
                    using var document = JsonDocument.Parse(line);
                    var root = document.RootElement;
                    var command = root.TryGetProperty("cmd", out var cmdElement)
                        ? cmdElement.GetString()
                        : null;
                    switch (command)
                    {
                        case "create":
                        {
                            var slot = ReadSlot(root);
                            if (pads.ContainsKey(slot))
                            {
                                await SendSlotReadyAsync(slot);
                                break;
                            }
                            if (!driverInstalled)
                            {
                                context.InstallDriver();
                                driverInstalled = true;
                            }
                            var controller = context.CreateController(profile, $"r2p-slot-{slot}");
                            var entry = BuildEntry(controller, profile, slot);
                            pads[slot] = entry;
                            await SendSlotReadyAsync(slot);
                            Log($"slot={slot} created transport={controller.TransportIndex} backend={controller.Backend}");
                            break;
                        }
                        case "state":
                        {
                            var slot = ReadSlot(root);
                            if (pads.TryGetValue(slot, out var entry))
                            {
                                SubmitState(entry, root);
                            }
                            break;
                        }
                        case "reset":
                        {
                            var slot = ReadSlot(root);
                            if (pads.TryGetValue(slot, out var entry))
                            {
                                SubmitNeutral(entry);
                            }
                            break;
                        }
                        case "remove":
                        {
                            var slot = ReadSlot(root);
                            if (pads.Remove(slot, out var entry))
                            {
                                entry.Controller.Dispose();
                                await SendEventAsync(new Dictionary<string, object?>
                                {
                                    ["event"] = "slot_removed",
                                    ["slot"] = slot,
                                });
                                Log($"slot={slot} removed");
                            }
                            break;
                        }
                        case "stop":
                            foreach (var entry in pads.Values)
                            {
                                try
                                {
                                    SubmitNeutral(entry);
                                    entry.Controller.Dispose();
                                }
                                catch (Exception error)
                                {
                                    Log($"dispose error: {error.Message}");
                                }
                            }
                            pads.Clear();
                            await SendEventAsync(new Dictionary<string, object?> { ["event"] = "stopped" });
                            return 0;
                        default:
                            await SendErrorAsync(null, $"unknown command: {command}");
                            break;
                    }
                }
                catch (Exception error)
                {
                    Log($"command error: {error}");
                    await SendErrorAsync(null, error.Message);
                }
            }
            return 0;
        }
        catch (Exception error)
        {
            Log($"fatal: {error}");
            try
            {
                await SendErrorAsync(null, error.Message);
            }
            catch
            {
                // Pipe is already gone.
            }
            return 1;
        }
        finally
        {
            _pipe = null;
        }
    }

    private static string? ParsePipeName(string[] args)
    {
        for (var index = 0; index < args.Length - 1; index++)
        {
            if (args[index] == "--pipe")
            {
                return args[index + 1];
            }
        }
        return null;
    }

    private static NamedPipeServerStream CreatePipe(string pipeName)
    {
        var security = new PipeSecurity();
        var user = WindowsIdentity.GetCurrent().User;
        if (user is not null)
        {
            security.AddAccessRule(
                new PipeAccessRule(user, PipeAccessRights.ReadWrite, AccessControlType.Allow));
        }
        security.AddAccessRule(
            new PipeAccessRule(
                new SecurityIdentifier(WellKnownSidType.BuiltinAdministratorsSid, null),
                PipeAccessRights.FullControl,
                AccessControlType.Allow));
        security.AddAccessRule(
            new PipeAccessRule(
                new SecurityIdentifier(WellKnownSidType.LocalSystemSid, null),
                PipeAccessRights.FullControl,
                AccessControlType.Allow));
        return NamedPipeServerStreamAcl.Create(
            pipeName,
            PipeDirection.InOut,
            1,
            PipeTransmissionMode.Byte,
            PipeOptions.Asynchronous,
            4096,
            4096,
            security);
    }

    private static int ReadPhysicalMask()
    {
        var mask = 0;
        for (uint index = 0; index < 4; index++)
        {
            try
            {
                if (XInputGetState(index, out _) == 0)
                {
                    mask |= 1 << (int)index;
                }
            }
            catch
            {
                // XInput is unavailable on this machine.
            }
        }
        return mask;
    }

    private static PadEntry BuildEntry(HMController controller, HMProfile profile, int slot)
    {
        var sticks = profile.Sticks;
        var triggers = profile.Triggers;
        var leftX = sticks.Count > 0 ? sticks[0].XAxis : HMAxis.X;
        var leftY = sticks.Count > 0 ? sticks[0].YAxis : HMAxis.Y;
        var rightX = sticks.Count > 1 ? sticks[1].XAxis : HMAxis.Rx;
        var rightY = sticks.Count > 1 ? sticks[1].YAxis : HMAxis.Ry;
        var leftTrigger = triggers.Count > 0 ? triggers[0].Axis : HMAxis.Vx;
        var rightTrigger = triggers.Count > 1 ? triggers[1].Axis : HMAxis.Vy;
        var axes = new Dictionary<HMAxis, float>
        {
            [leftX] = 0.5f,
            [leftY] = 0.5f,
            [rightX] = 0.5f,
            [rightY] = 0.5f,
            [leftTrigger] = 0f,
            [rightTrigger] = 0f,
        };
        var entry = new PadEntry
        {
            Controller = controller,
            Axes = axes,
            LeftX = leftX,
            LeftY = leftY,
            RightX = rightX,
            RightY = rightY,
            LeftTrigger = leftTrigger,
            RightTrigger = rightTrigger,
        };
        controller.OutputDecoded += (_, eventArgs) => OnOutputDecoded(entry, slot, eventArgs);
        SubmitNeutral(entry);
        return entry;
    }

    private static void OnOutputDecoded(PadEntry entry, int slot, HMOutputDecodedEventArgs args)
    {
        try
        {
            var fields = args.Fields;
            if (fields is null)
            {
                return;
            }
            var left = ReadMotor(fields, "leftMotor");
            var right = ReadMotor(fields, "rightMotor");
            if (Math.Abs(left - entry.LastLeftRumble) < 0.004f &&
                Math.Abs(right - entry.LastRightRumble) < 0.004f)
            {
                return;
            }
            entry.LastLeftRumble = left;
            entry.LastRightRumble = right;
            RumbleQueue.Enqueue(new Dictionary<string, object?>
            {
                ["event"] = "rumble",
                ["slot"] = slot,
                ["left"] = left,
                ["right"] = right,
            });
        }
        catch (Exception error)
        {
            Log($"rumble error: {error.Message}");
        }
    }

    private static float ReadMotor(IReadOnlyDictionary<string, object> fields, string key)
    {
        if (!fields.TryGetValue(key, out var raw) || raw is null)
        {
            return 0f;
        }
        double value;
        try
        {
            value = Convert.ToDouble(raw, CultureInfo.InvariantCulture);
        }
        catch
        {
            return 0f;
        }
        if (!double.IsFinite(value))
        {
            return 0f;
        }
        if (value > 1.0)
        {
            value /= 255.0;
        }
        return (float)Math.Clamp(value, 0.0, 1.0);
    }

    private static int ReadSlot(JsonElement root)
    {
        var slot = root.GetProperty("slot").GetInt32();
        if (slot < 1 || slot > 4)
        {
            throw new ArgumentOutOfRangeException(nameof(slot), $"invalid slot {slot}");
        }
        return slot;
    }

    private static float ReadFloat(JsonElement root, string name)
    {
        if (!root.TryGetProperty(name, out var element))
        {
            return 0f;
        }
        return element.GetSingle();
    }

    private static uint ReadUInt(JsonElement root, string name)
    {
        if (!root.TryGetProperty(name, out var element))
        {
            return 0;
        }
        return element.GetUInt32();
    }

    private static HMHat HatFromDpad(uint dpad)
    {
        const uint up = 1;
        const uint down = 2;
        const uint left = 4;
        const uint right = 8;
        return dpad switch
        {
            up => HMHat.North,
            up | right => HMHat.NorthEast,
            right => HMHat.East,
            down | right => HMHat.SouthEast,
            down => HMHat.South,
            down | left => HMHat.SouthWest,
            left => HMHat.West,
            up | left => HMHat.NorthWest,
            _ => HMHat.None,
        };
    }

    private static float AxisValue(float value)
    {
        if (!float.IsFinite(value))
        {
            return 0.5f;
        }
        return 0.5f + 0.5f * Math.Clamp(value, -1f, 1f);
    }

    private static float TriggerValue(float value)
    {
        if (!float.IsFinite(value))
        {
            return 0f;
        }
        return Math.Clamp(value, 0f, 1f);
    }

    private static void SubmitState(PadEntry entry, JsonElement root)
    {
        entry.Axes[entry.LeftX] = AxisValue(ReadFloat(root, "lx"));
        entry.Axes[entry.LeftY] = AxisValue(ReadFloat(root, "ly"));
        entry.Axes[entry.RightX] = AxisValue(ReadFloat(root, "rx"));
        entry.Axes[entry.RightY] = AxisValue(ReadFloat(root, "ry"));
        entry.Axes[entry.LeftTrigger] = TriggerValue(ReadFloat(root, "lt"));
        entry.Axes[entry.RightTrigger] = TriggerValue(ReadFloat(root, "rt"));
        var state = new HMGamepadState
        {
            Axes = entry.Axes,
            Buttons = (HMButton)ReadUInt(root, "buttons"),
            Hat = HatFromDpad(ReadUInt(root, "dpad")),
        };
        entry.Controller.SubmitState(state);
    }

    private static void SubmitNeutral(PadEntry entry)
    {
        entry.Axes[entry.LeftX] = 0.5f;
        entry.Axes[entry.LeftY] = 0.5f;
        entry.Axes[entry.RightX] = 0.5f;
        entry.Axes[entry.RightY] = 0.5f;
        entry.Axes[entry.LeftTrigger] = 0f;
        entry.Axes[entry.RightTrigger] = 0f;
        entry.Controller.SubmitState(new HMGamepadState
        {
            Axes = entry.Axes,
            Buttons = HMButton.None,
            Hat = HMHat.None,
        });
    }

    private static Task SendSlotReadyAsync(int slot)
    {
        return SendEventAsync(new Dictionary<string, object?>
        {
            ["event"] = "slot_ready",
            ["slot"] = slot,
        });
    }

    private static async Task SendErrorAsync(int? slot, string message)
    {
        try
        {
            await SendEventAsync(new Dictionary<string, object?>
            {
                ["event"] = "error",
                ["slot"] = slot,
                ["message"] = message,
            });
        }
        catch
        {
            // Pipe closed.
        }
    }

    private static async Task SendEventAsync(Dictionary<string, object?> payload)
    {
        var pipe = _pipe;
        if (pipe is null)
        {
            return;
        }
        var bytes = Encoding.UTF8.GetBytes(JsonSerializer.Serialize(payload) + "\n");
        await WriteLock.WaitAsync();
        try
        {
            await pipe.WriteAsync(bytes, 0, bytes.Length);
        }
        finally
        {
            WriteLock.Release();
        }
    }

    private static void Log(string message)
    {
        try
        {
            var dir = Path.Combine(
                Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
                "r2p",
                "logs");
            Directory.CreateDirectory(dir);
            var stamp = DateTimeOffset.UtcNow.ToString("O", CultureInfo.InvariantCulture);
            File.AppendAllText(
                Path.Combine(dir, "gamepad-helper.log"),
                $"{stamp} {message}{Environment.NewLine}");
        }
        catch
        {
            // Logging must never break the helper.
        }
    }
}
