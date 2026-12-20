#nullable enable

using System;
using System.Collections.Concurrent;
using System.Collections.Generic;
using System.ComponentModel;
using System.Globalization;
using System.IO;
using System.IO.Pipes;
using System.Linq;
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
    internal const string ServiceName = "r2p-gamepad";
    internal const string ServiceDisplayName = "r2p Gamepad Service";
    internal const string ServicePipeName = "r2p-gamepad-service";
    private const string ProfileId = "xbox-360-wired";

    private static readonly SemaphoreSlim WriteLock = new(1, 1);
    private static readonly ConcurrentQueue<Dictionary<string, object?>> RumbleQueue = new();
    private static Stream? _pipe;
    private static bool _serviceMode;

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
        if (args.Contains("--install-service"))
        {
            return ServiceInstaller.Install();
        }
        if (args.Contains("--uninstall-service"))
        {
            return ServiceInstaller.Uninstall();
        }
        if (args.Contains("--service"))
        {
            _serviceMode = true;
            return WindowsServiceHost.Run();
        }
        if (args.Contains("--service-pipe"))
        {
            _serviceMode = true;
            using var cts = new CancellationTokenSource();
            try
            {
                Console.CancelKeyPress += (_, eventArgs) =>
                {
                    eventArgs.Cancel = true;
                    cts.Cancel();
                };
            }
            catch
            {
                // No console attached.
            }
            try
            {
                await RunServicePipeLoopAsync(cts.Token);
                return 0;
            }
            catch (Exception error)
            {
                Log($"service-pipe fatal: {error}");
                return 1;
            }
        }
        var pipeName = ParsePipeName(args);
        if (pipeName is null)
        {
            Log("missing --pipe argument");
            return 2;
        }
        try
        {
            using var pipe = CreateUserPipe(pipeName);
            pipe.WaitForConnection();
            await ServeConnectionAsync(pipe, serviceMode: false, CancellationToken.None);
            return 0;
        }
        catch (Exception error)
        {
            Log($"fatal: {error}");
            return 1;
        }
    }

    internal static async Task RunServicePipeLoopAsync(CancellationToken cancellationToken)
    {
        Log("service pipe loop started");
        while (!cancellationToken.IsCancellationRequested)
        {
            using var pipe = CreateServicePipe(ServicePipeName);
            try
            {
                await pipe.WaitForConnectionAsync(cancellationToken);
            }
            catch (OperationCanceledException)
            {
                break;
            }
            Log("host connected");
            await ServeConnectionAsync(pipe, serviceMode: true, cancellationToken);
            Log("host disconnected");
        }
        Log("service pipe loop stopped");
    }

    private static async Task ServeConnectionAsync(
        Stream pipe,
        bool serviceMode,
        CancellationToken cancellationToken)
    {
        _pipe = pipe;
        var pads = new Dictionary<int, PadEntry>();
        try
        {
            using var context = new HMContext();
            context.LoadDefaultProfiles();
            var profile = context.GetProfile(ProfileId)
                ?? throw new InvalidOperationException($"HIDMaestro profile '{ProfileId}' is unavailable");
            var physicalMask = ReadPhysicalMask();
            await SendEventAsync(new Dictionary<string, object?>
            {
                ["event"] = "hello",
                ["physical_mask"] = physicalMask,
                ["profile"] = ProfileId,
            });
            Log($"helper ready physical_mask={physicalMask} service={serviceMode}");

            var driverInstalled = false;
            using var reader = new StreamReader(pipe, Encoding.UTF8, false, 4096, leaveOpen: true);
            var readTask = ReadLineSafeAsync(reader, cancellationToken);
            while (true)
            {
                while (RumbleQueue.TryDequeue(out var rumble))
                {
                    await SendEventAsync(rumble);
                }
                if (cancellationToken.IsCancellationRequested)
                {
                    break;
                }
                var delayTask = Task.Delay(10, cancellationToken);
                var completed = await Task.WhenAny(readTask, delayTask);
                if (completed != readTask)
                {
                    continue;
                }
                var line = await readTask;
                if (line is null)
                {
                    break;
                }
                readTask = ReadLineSafeAsync(reader, cancellationToken);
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
                                try
                                {
                                    SubmitNeutral(entry);
                                    entry.Controller.Dispose();
                                }
                                catch (Exception error)
                                {
                                    Log($"dispose error: {error.Message}");
                                }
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
                            CleanupPads(pads);
                            await SendEventAsync(new Dictionary<string, object?> { ["event"] = "stopped" });
                            return;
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
        }
        catch (Exception error)
        {
            Log($"connection fatal: {error}");
            try
            {
                await SendErrorAsync(null, error.Message);
            }
            catch
            {
                // Pipe is already gone.
            }
        }
        finally
        {
            CleanupPads(pads);
            RumbleQueue.Clear();
            _pipe = null;
        }
    }

    private static void CleanupPads(Dictionary<int, PadEntry> pads)
    {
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
    }

    private static async Task<string?> ReadLineSafeAsync(StreamReader reader, CancellationToken token)
    {
        try
        {
            return token.CanBeCanceled
                ? await reader.ReadLineAsync(token)
                : await reader.ReadLineAsync();
        }
        catch (OperationCanceledException)
        {
            return null;
        }
        catch (ObjectDisposedException)
        {
            return null;
        }
        catch (IOException)
        {
            return null;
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

    private static void AddAdminAndSystemAccess(PipeSecurity security)
    {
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
    }

    private static NamedPipeServerStream CreateUserPipe(string pipeName)
    {
        var security = new PipeSecurity();
        var user = WindowsIdentity.GetCurrent().User;
        if (user is not null)
        {
            security.AddAccessRule(
                new PipeAccessRule(user, PipeAccessRights.ReadWrite, AccessControlType.Allow));
        }
        AddAdminAndSystemAccess(security);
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

    private static NamedPipeServerStream CreateServicePipe(string pipeName)
    {
        var security = new PipeSecurity();
        AddAdminAndSystemAccess(security);
        security.AddAccessRule(
            new PipeAccessRule(
                new SecurityIdentifier(WellKnownSidType.InteractiveSid, null),
                PipeAccessRights.ReadWrite,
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

    internal static void Log(string message)
    {
        try
        {
            var root = _serviceMode
                ? Environment.GetFolderPath(Environment.SpecialFolder.CommonApplicationData)
                : Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
            var dir = Path.Combine(root, "r2p", "logs");
            Directory.CreateDirectory(dir);
            var stamp = DateTimeOffset.UtcNow.ToString("O", CultureInfo.InvariantCulture);
            File.AppendAllText(
                Path.Combine(dir, "gamepad-helper.log"),
                $"{stamp} {message}{Environment.NewLine}");
        }
        catch
        {
            try
            {
                var dir = Path.Combine(Path.GetTempPath(), "r2p-logs");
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
}

internal static class WindowsServiceHost
{
    private const uint SERVICE_WIN32_OWN_PROCESS = 0x00000010;
    private const uint SERVICE_START_PENDING = 2;
    private const uint SERVICE_STOP_PENDING = 3;
    private const uint SERVICE_RUNNING = 4;
    private const uint SERVICE_STOPPED = 1;
    private const uint SERVICE_ACCEPT_STOP = 1;
    private const uint SERVICE_ACCEPT_SHUTDOWN = 4;
    private const uint SERVICE_CONTROL_STOP = 1;
    private const uint SERVICE_CONTROL_SHUTDOWN = 5;

    private static IntPtr _statusHandle;
    private static CancellationTokenSource? _cts;
    private static Task? _serverTask;
    private static uint _currentState = SERVICE_START_PENDING;
    private static ServiceMainDelegate? _serviceMain;
    private static HandlerDelegate? _handler;

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    private struct SERVICE_TABLE_ENTRY
    {
        [MarshalAs(UnmanagedType.LPWStr)]
        public string? ServiceName;
        public IntPtr ServiceProc;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct SERVICE_STATUS
    {
        public uint ServiceType;
        public uint CurrentState;
        public uint ControlsAccepted;
        public uint Win32ExitCode;
        public uint ServiceSpecificExitCode;
        public uint CheckPoint;
        public uint WaitHint;
    }

    [UnmanagedFunctionPointer(CallingConvention.Winapi)]
    private delegate void ServiceMainDelegate(int argc, IntPtr argv);

    [UnmanagedFunctionPointer(CallingConvention.Winapi)]
    private delegate uint HandlerDelegate(uint control, uint eventType, IntPtr eventData, IntPtr context);

    [DllImport("advapi32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    private static extern bool StartServiceCtrlDispatcher([In] SERVICE_TABLE_ENTRY[] serviceStartTable);

    [DllImport("advapi32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    private static extern IntPtr RegisterServiceCtrlHandlerEx(
        string serviceName,
        IntPtr handler,
        IntPtr context);

    [DllImport("advapi32.dll", SetLastError = true)]
    private static extern bool SetServiceStatus(IntPtr statusHandle, ref SERVICE_STATUS status);

    internal static int Run()
    {
        _serviceMain = ServiceMain;
        _handler = HandleControl;
        var table = new SERVICE_TABLE_ENTRY[]
        {
            new()
            {
                ServiceName = Program.ServiceName,
                ServiceProc = Marshal.GetFunctionPointerForDelegate(_serviceMain),
            },
            default,
        };
        if (!StartServiceCtrlDispatcher(table))
        {
            var error = Marshal.GetLastWin32Error();
            Program.Log($"service dispatcher failed: {error}");
            return 1;
        }
        return 0;
    }

    private static void ServiceMain(int argc, IntPtr argv)
    {
        _handler ??= HandleControl;
        _statusHandle = RegisterServiceCtrlHandlerEx(
            Program.ServiceName,
            Marshal.GetFunctionPointerForDelegate(_handler),
            IntPtr.Zero);
        if (_statusHandle == IntPtr.Zero)
        {
            Program.Log($"register handler failed: {Marshal.GetLastWin32Error()}");
            return;
        }
        ReportStatus(SERVICE_START_PENDING, SERVICE_ACCEPT_STOP | SERVICE_ACCEPT_SHUTDOWN, 3000);
        _cts = new CancellationTokenSource();
        var token = _cts.Token;
        _serverTask = Task.Run(async () =>
        {
            try
            {
                await Program.RunServicePipeLoopAsync(token);
            }
            catch (Exception error)
            {
                Program.Log($"service loop error: {error}");
            }
        });
        ReportStatus(SERVICE_RUNNING, SERVICE_ACCEPT_STOP | SERVICE_ACCEPT_SHUTDOWN, 0);
        token.WaitHandle.WaitOne();
        ReportStatus(SERVICE_STOP_PENDING, 0, 5000);
        _cts.Cancel();
        try
        {
            _serverTask.Wait(TimeSpan.FromSeconds(5));
        }
        catch
        {
            // Server loop errors are logged inside the task.
        }
        _cts.Dispose();
        _cts = null;
        _serverTask = null;
        ReportStatus(SERVICE_STOPPED, 0, 0);
    }

    private static uint HandleControl(uint control, uint eventType, IntPtr eventData, IntPtr context)
    {
        if (control == SERVICE_CONTROL_STOP || control == SERVICE_CONTROL_SHUTDOWN)
        {
            _cts?.Cancel();
        }
        return 0;
    }

    private static void ReportStatus(uint state, uint controlsAccepted, uint waitHint)
    {
        _currentState = state;
        if (_statusHandle == IntPtr.Zero)
        {
            return;
        }
        var status = new SERVICE_STATUS
        {
            ServiceType = SERVICE_WIN32_OWN_PROCESS,
            CurrentState = state,
            ControlsAccepted = controlsAccepted,
            Win32ExitCode = 0,
            ServiceSpecificExitCode = 0,
            CheckPoint = 0,
            WaitHint = waitHint,
        };
        SetServiceStatus(_statusHandle, ref status);
    }
}

internal static class ServiceInstaller
{
    private const uint SC_MANAGER_ALL_ACCESS = 0xF003F;
    private const uint SERVICE_ALL_ACCESS = 0xF01FF;
    private const uint SERVICE_QUERY_STATUS = 0x0004;
    private const uint SERVICE_STOP = 0x0020;
    private const uint SERVICE_DELETE = 0x00010000;
    private const uint SERVICE_WIN32_OWN_PROCESS = 0x00000010;
    private const uint SERVICE_AUTO_START = 0x00000002;
    private const uint SERVICE_ERROR_NORMAL = 0x00000001;
    private const uint SERVICE_CONTROL_STOP = 0x00000001;
    private const uint SERVICE_STOPPED = 1;
    private const uint SERVICE_STOP_PENDING = 3;
    private const uint SERVICE_RUNNING = 4;
    private const int ERROR_SERVICE_EXISTS = 1073;
    private const int ERROR_SERVICE_ALREADY_RUNNING = 1056;
    private const int ERROR_SERVICE_DOES_NOT_EXIST = 1060;
    private const uint SERVICE_CONFIG_DESCRIPTION = 1;

    [StructLayout(LayoutKind.Sequential)]
    private struct SERVICE_STATUS
    {
        public uint ServiceType;
        public uint CurrentState;
        public uint ControlsAccepted;
        public uint Win32ExitCode;
        public uint ServiceSpecificExitCode;
        public uint CheckPoint;
        public uint WaitHint;
    }

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    private struct SERVICE_DESCRIPTION
    {
        [MarshalAs(UnmanagedType.LPWStr)]
        public string? Description;
    }

    [DllImport("advapi32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    private static extern IntPtr OpenSCManager(string? machineName, string? databaseName, uint access);

    [DllImport("advapi32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    private static extern IntPtr OpenService(IntPtr scManager, string serviceName, uint access);

    [DllImport("advapi32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    private static extern IntPtr CreateService(
        IntPtr scManager,
        string serviceName,
        string displayName,
        uint desiredAccess,
        uint serviceType,
        uint startType,
        uint errorControl,
        string binaryPathName,
        string? loadOrderGroup,
        IntPtr tagId,
        string? dependencies,
        string? serviceStartName,
        string? password);

    [DllImport("advapi32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    private static extern bool ChangeServiceConfig(
        IntPtr service,
        uint serviceType,
        uint startType,
        uint errorControl,
        string? binaryPathName,
        string? loadOrderGroup,
        IntPtr tagId,
        string? dependencies,
        string? serviceStartName,
        string? password,
        string? displayName);

    [DllImport("advapi32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    private static extern bool ChangeServiceConfig2(
        IntPtr service,
        uint infoLevel,
        ref SERVICE_DESCRIPTION info);

    [DllImport("advapi32.dll", SetLastError = true)]
    private static extern bool StartService(IntPtr service, int numServiceArgs, IntPtr serviceArgVectors);

    [DllImport("advapi32.dll", SetLastError = true)]
    private static extern bool ControlService(IntPtr service, uint control, out SERVICE_STATUS status);

    [DllImport("advapi32.dll", SetLastError = true)]
    private static extern bool QueryServiceStatus(IntPtr service, out SERVICE_STATUS status);

    [DllImport("advapi32.dll", SetLastError = true)]
    private static extern bool DeleteService(IntPtr service);

    [DllImport("advapi32.dll", SetLastError = true)]
    private static extern bool CloseServiceHandle(IntPtr handle);

    public static int Install()
    {
        try
        {
            EnsureAdministrator();
            var installDir = InstallDirectory();
            var sourceDir = TrimDirectory(AppContext.BaseDirectory);
            StopExistingService();
            if (!string.Equals(sourceDir, installDir, StringComparison.OrdinalIgnoreCase))
            {
                CopyDirectory(sourceDir, installDir);
            }
            var binPath = BuildServiceBinPath(installDir);
            IntPtr scm = OpenSCManager(null, null, SC_MANAGER_ALL_ACCESS);
            if (scm == IntPtr.Zero)
            {
                throw new Win32Exception(Marshal.GetLastWin32Error(), "OpenSCManager failed");
            }
            try
            {
                IntPtr service = OpenService(scm, Program.ServiceName, SERVICE_ALL_ACCESS);
                if (service == IntPtr.Zero)
                {
                    service = CreateService(
                        scm,
                        Program.ServiceName,
                        Program.ServiceDisplayName,
                        SERVICE_ALL_ACCESS,
                        SERVICE_WIN32_OWN_PROCESS,
                        SERVICE_AUTO_START,
                        SERVICE_ERROR_NORMAL,
                        binPath,
                        null,
                        IntPtr.Zero,
                        null,
                        null,
                        null);
                    if (service == IntPtr.Zero)
                    {
                        var error = Marshal.GetLastWin32Error();
                        if (error == ERROR_SERVICE_EXISTS)
                        {
                            service = OpenService(scm, Program.ServiceName, SERVICE_ALL_ACCESS);
                        }
                        if (service == IntPtr.Zero)
                        {
                            throw new Win32Exception(error, "CreateService failed");
                        }
                    }
                }
                try
                {
                    if (!ChangeServiceConfig(
                            service,
                            SERVICE_WIN32_OWN_PROCESS,
                            SERVICE_AUTO_START,
                            SERVICE_ERROR_NORMAL,
                            binPath,
                            null,
                            IntPtr.Zero,
                            null,
                            null,
                            null,
                            Program.ServiceDisplayName))
                    {
                        throw new Win32Exception(
                            Marshal.GetLastWin32Error(),
                            "ChangeServiceConfig failed");
                    }
                    SetDescription(service);
                    if (!StartService(service, 0, IntPtr.Zero))
                    {
                        var error = Marshal.GetLastWin32Error();
                        if (error != ERROR_SERVICE_ALREADY_RUNNING)
                        {
                            throw new Win32Exception(error, "StartService failed");
                        }
                    }
                    WaitForState(service, SERVICE_RUNNING, TimeSpan.FromSeconds(15));
                }
                finally
                {
                    CloseServiceHandle(service);
                }
            }
            finally
            {
                CloseServiceHandle(scm);
            }
            Program.Log($"service installed and running: {binPath}");
            return 0;
        }
        catch (Exception error)
        {
            Program.Log($"install failed: {error}");
            return 1;
        }
    }

    public static int Uninstall()
    {
        try
        {
            EnsureAdministrator();
            IntPtr scm = OpenSCManager(null, null, SC_MANAGER_ALL_ACCESS);
            if (scm == IntPtr.Zero)
            {
                throw new Win32Exception(Marshal.GetLastWin32Error(), "OpenSCManager failed");
            }
            try
            {
                IntPtr service = OpenService(
                    scm,
                    Program.ServiceName,
                    SERVICE_STOP | SERVICE_QUERY_STATUS | SERVICE_DELETE);
                if (service == IntPtr.Zero)
                {
                    var error = Marshal.GetLastWin32Error();
                    if (error == ERROR_SERVICE_DOES_NOT_EXIST)
                    {
                        Program.Log("service not installed");
                        return 0;
                    }
                    throw new Win32Exception(error, "OpenService failed");
                }
                try
                {
                    QueryServiceStatus(service, out var status);
                    if (status.CurrentState != SERVICE_STOPPED)
                    {
                        ControlService(service, SERVICE_CONTROL_STOP, out _);
                        WaitForState(service, SERVICE_STOPPED, TimeSpan.FromSeconds(10));
                    }
                    if (!DeleteService(service))
                    {
                        throw new Win32Exception(Marshal.GetLastWin32Error(), "DeleteService failed");
                    }
                }
                finally
                {
                    CloseServiceHandle(service);
                }
            }
            finally
            {
                CloseServiceHandle(scm);
            }
            Program.Log("service uninstalled");
            return 0;
        }
        catch (Exception error)
        {
            Program.Log($"uninstall failed: {error}");
            return 1;
        }
    }

    private static void EnsureAdministrator()
    {
        using var identity = WindowsIdentity.GetCurrent();
        var principal = new WindowsPrincipal(identity);
        if (!principal.IsInRole(WindowsBuiltInRole.Administrator))
        {
            throw new UnauthorizedAccessException("Administrator rights are required");
        }
    }

    private static string InstallDirectory()
    {
        return Path.Combine(
            Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles),
            "r2p",
            "gamepad");
    }

    private static string TrimDirectory(string path)
    {
        return path.TrimEnd(Path.DirectorySeparatorChar, Path.AltDirectorySeparatorChar);
    }

    private static void CopyDirectory(string sourceDir, string targetDir)
    {
        Directory.CreateDirectory(targetDir);
        foreach (var sourceFile in Directory.GetFiles(sourceDir, "*", SearchOption.AllDirectories))
        {
            var relative = Path.GetRelativePath(sourceDir, sourceFile);
            var targetFile = Path.Combine(targetDir, relative);
            var parent = Path.GetDirectoryName(targetFile);
            if (!string.IsNullOrEmpty(parent))
            {
                Directory.CreateDirectory(parent);
            }
            File.Copy(sourceFile, targetFile, overwrite: true);
        }
    }

    private static string BuildServiceBinPath(string installDir)
    {
        var dll = Path.Combine(installDir, "r2p-gamepad.dll");
        if (!File.Exists(dll))
        {
            throw new FileNotFoundException("gamepad helper binary not found", dll);
        }
        var dotnet = ResolveDotnetPath();
        return $"\"{dotnet}\" \"{dll}\" --service";
    }

    private static string ResolveDotnetPath()
    {
        var processPath = Environment.ProcessPath;
        if (!string.IsNullOrEmpty(processPath) &&
            Path.GetFileName(processPath).Equals("dotnet.exe", StringComparison.OrdinalIgnoreCase))
        {
            return processPath;
        }
        var dotnetRoot = Environment.GetEnvironmentVariable("DOTNET_ROOT");
        if (!string.IsNullOrEmpty(dotnetRoot))
        {
            var candidate = Path.Combine(dotnetRoot, "dotnet.exe");
            if (File.Exists(candidate))
            {
                return candidate;
            }
        }
        var programFiles = Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles);
        var defaultPath = Path.Combine(programFiles, "dotnet", "dotnet.exe");
        if (File.Exists(defaultPath))
        {
            return defaultPath;
        }
        throw new FileNotFoundException("dotnet.exe not found");
    }

    private static void StopExistingService()
    {
        IntPtr scm = OpenSCManager(null, null, SC_MANAGER_ALL_ACCESS);
        if (scm == IntPtr.Zero)
        {
            throw new Win32Exception(Marshal.GetLastWin32Error(), "OpenSCManager failed");
        }
        try
        {
            IntPtr service = OpenService(scm, Program.ServiceName, SERVICE_STOP | SERVICE_QUERY_STATUS);
            if (service == IntPtr.Zero)
            {
                var error = Marshal.GetLastWin32Error();
                if (error == ERROR_SERVICE_DOES_NOT_EXIST)
                {
                    return;
                }
                throw new Win32Exception(error, "OpenService failed");
            }
            try
            {
                QueryServiceStatus(service, out var status);
                if (status.CurrentState != SERVICE_STOPPED)
                {
                    if (!ControlService(service, SERVICE_CONTROL_STOP, out _))
                    {
                        var error = Marshal.GetLastWin32Error();
                        if (error != 1062)
                        {
                            throw new Win32Exception(error, "ControlService stop failed");
                        }
                    }
                    WaitForState(service, SERVICE_STOPPED, TimeSpan.FromSeconds(10));
                }
            }
            finally
            {
                CloseServiceHandle(service);
            }
        }
        finally
        {
            CloseServiceHandle(scm);
        }
    }

    private static void WaitForState(IntPtr service, uint desiredState, TimeSpan timeout)
    {
        var deadline = DateTime.UtcNow + timeout;
        while (DateTime.UtcNow < deadline)
        {
            if (QueryServiceStatus(service, out var status))
            {
                if (status.CurrentState == desiredState)
                {
                    return;
                }
            }
            Thread.Sleep(200);
        }
        throw new TimeoutException($"service did not reach state {desiredState}");
    }

    private static void SetDescription(IntPtr service)
    {
        var description = new SERVICE_DESCRIPTION
        {
            Description = "Provides virtual XInput gamepads for r2p over a local named pipe.",
        };
        if (!ChangeServiceConfig2(service, SERVICE_CONFIG_DESCRIPTION, ref description))
        {
            Program.Log($"service description update failed: {Marshal.GetLastWin32Error()}");
        }
    }
}
