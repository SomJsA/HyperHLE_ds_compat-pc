using System;
using System.Collections.Generic;
using System.Globalization;
using System.Drawing;
using System.Windows.Forms;
namespace DeadSpaceBootstrap
{
    internal sealed partial class LauncherForm
    {
        private const string AutomaticRenderScale = "屏幕匹配（启动时识别）";
        private readonly Label renderResolutionSummary = new Label();
        private bool AutomaticRenderSelected { get { return DeadSpaceUi.UiLanguage.EquivalentLabel(Convert.ToString(scaleHack.SelectedItem),AutomaticRenderScale); } }
        private readonly RadioButton modeNative = new RadioButton();
        private readonly RadioButton modeSmart = new RadioButton();
        private readonly RadioButton modeCustom = new RadioButton();
        private int SmartReferenceHeight(string output)
        {
            if (!String.IsNullOrEmpty(output))
            {
                string[] parts = output.Split('x');
                int height;
                if (parts.Length == 2 && Int32.TryParse(parts[1], out height) && height > 0) return height;
            }
            if (detectedHardware.Height > 0) return detectedHardware.Height;
            throw new InvalidOperationException("无法确定目标输出高度。");
        }
        private readonly CheckBox customFollowOutput = new CheckBox();
        private void ResolveResolution(out string outputSize, out int renderScale, out bool followOutput)
        {
            outputSize = SelectedOutputSize();
            followOutput = false;
            if (resolutionMode == "native") renderScale = 1;
            else if (resolutionMode == "smart")
            {
                renderScale = AutomaticScaleForResource(SmartReferenceHeight(outputSize));
                followOutput = resourceProfile != null && resourceProfile.Id == "current";
            }
            else
            {
                renderScale = SelectedRenderScale();
                followOutput = arbitraryAspect && resourceProfile != null && resourceProfile.Id == "current";
            }
        }
        // The window uses the rotated extent. Keep the launcher summary, first
        // launch review, diagnostic JSON and --screen-size on the same axes.
        private void ResolveDisplayBase(string outputSize, bool followOutput, out int width, out int height)
        {
            width = ResourceBaseWidth;
            height = ResourceBaseHeight;
            if (!followOutput || String.IsNullOrEmpty(outputSize)) return;
            string[] parts = outputSize.Split('x');
            int outputWidth, outputHeight;
            if (parts.Length != 2 || !Int32.TryParse(parts[0], out outputWidth) || outputWidth <= 0
                || !Int32.TryParse(parts[1], out outputHeight) || outputHeight <= 0)
                throw new InvalidOperationException("输出分辨率格式无效。");
            PcRenderResolution.GuestExtentForOutput(outputWidth, outputHeight, out height, out width);
        }
        private string ResolvedInternalSize(int scale, string outputSize, bool followOutput)
        {
            int width, height;
            ResolveDisplayBase(outputSize, followOutput, out width, out height);
            return RenderPixels(scale, width, height) + " × " + RenderPixels(scale, height, width);
        }
        private bool LegacyIpaResolution { get { return resourceProfile != null && resourceProfile.Id != "current"; } }
        private bool IpadGuestResolution { get { return resourceProfile != null && resourceProfile.Id.StartsWith("ipad-", StringComparison.OrdinalIgnoreCase); } }
        private int ResourceRenderScaleCap { get { return 32; } }
        private int ResourceBaseWidth { get { return IpadGuestResolution ? 768 : LegacyIpaResolution ? 320 : PcRenderResolution.BaseWidth; } }
        private int ResourceBaseHeight { get { return IpadGuestResolution ? 1024 : LegacyIpaResolution ? 480 : PcRenderResolution.BaseHeight; } }
        private int EffectiveRenderScale(int scale) { return Math.Min(scale, ResourceRenderScaleCap); }
        private string ResourceRenderSize(int scale) { return checked(scale * ResourceBaseWidth) + " × " + checked(scale * ResourceBaseHeight); }
        private int AutomaticScaleForResource(int height)
        {
            return LegacyIpaResolution
                ? EffectiveRenderScale(PcRenderResolution.ScaleForGuestHeight(height, ResourceBaseHeight))
                : EffectiveRenderScale(PcRenderResolution.ScaleForHeight(height));
        }
        private int RenderReferenceHeight()
        {
            if (detectedHardware.Height > 0) return detectedHardware.Height;
            string output = displayResolution.SelectedIndex < 0 ? null : SelectedOutputSize();
            if (output != null) return Int32.Parse(output.Split('x')[1], CultureInfo.InvariantCulture);
            throw new InvalidOperationException("未识别物理屏幕高度，请先选择输出分辨率。");
        }
        private void BuildResolutionModeOptions(Panel page, int y)
        {
            var heading = new Label { Text = "分辨率模式", AutoSize = false };
            heading.SetBounds(30, y + 2, 154, 26);
            page.Controls.Add(heading);
            RadioButton[] buttons = { modeSmart, modeNative, modeCustom };
            string[] modes = { "smart", "native", "custom" };
            string[] labels = { "智能（默认）", "原味 3:2", "自定义" };
            for (int i = 0; i < buttons.Length; i++)
            {
                buttons[i].Text = labels[i];
                buttons[i].SetBounds(190 + i * 164, y, 160, 26);
                buttons[i].Checked = resolutionMode == modes[i];
                int index = i;
                buttons[i].CheckedChanged += delegate
                {
                    if (!buttons[index].Checked) return;
                    resolutionMode = modes[index];
                    ApplyResolutionModeUi();
                    RefreshRenderResolutionSummary();
                };
                page.Controls.Add(buttons[i]);
            }
            customFollowOutput.Text = "\u8ddf\u968f\u8f93\u51fa\u753b\u5e45\uff08\u771f\u753b\u5e45\uff09";
            customFollowOutput.SetBounds(190, y + 30, 470, 26);
            customFollowOutput.Checked = arbitraryAspect;
            customFollowOutput.CheckedChanged += delegate
            {
                arbitraryAspect = customFollowOutput.Checked;
                RefreshRenderResolutionSummary();
            };
            page.Controls.Add(customFollowOutput);
            ApplyResolutionModeUi();
        }
        private void RestoreResolutionModeUi()
        {
            // LoadSettings also runs on Undo, after the controls have been created.
            RadioButton selected = resolutionMode == "native" ? modeNative
                : resolutionMode == "custom" ? modeCustom : modeSmart;
            selected.Checked = true;
            customFollowOutput.Checked = arbitraryAspect;
            ApplyResolutionModeUi();
            RefreshRenderResolutionSummary();
        }
        private void ApplyResolutionModeUi()
        {
            scaleHack.Enabled = resolutionMode == "custom";
            customFollowOutput.Visible = resolutionMode == "custom";
            customFollowOutput.Enabled = resolutionMode == "custom";
        }
        private void BuildRenderResolutionSummary(Panel page)
        {
            // Keep the independent display controls and resolved result visible when advanced quality controls fold.
            var existing = new List<Control>();
            foreach (Control control in page.Controls) if (control.Top >= 96) existing.Add(control);
            foreach (Control control in existing) control.Top += 60;
            page.AutoScrollMinSize = new Size(page.AutoScrollMinSize.Width, page.AutoScrollMinSize.Height + 60);
            renderResolutionSummary.SetBounds(30, 96, 670, 52);
            page.Controls.Add(renderResolutionSummary);
            scaleHack.DropDownWidth = 420;
            scaleHack.SelectedIndexChanged += delegate
            {
                pendingScaleId = ParseScaleIdLabel(Convert.ToString(scaleHack.SelectedItem));
                RefreshRenderResolutionSummary();
            };
            displayResolution.SelectedIndexChanged += delegate { RefreshRenderResolutionSummary(); };
            RefreshRenderResolutionSummary();
        }
        private void RefreshRenderResolutionSummary()
        {
            if (scaleHack.SelectedIndex < 0) return;
            try {
                string output; int actual; bool follow;
                ResolveResolution(out output, out actual, out follow);
                bool en = DeadSpaceUi.UiLanguage.English;
                string modeLabel = resolutionMode == "native" ? (en ? "Original" : "原味")
                    : resolutionMode == "smart" ? (en ? "Smart" : "智能") : (en ? "Custom" : "自定义");
                string legacyNote = IpadGuestResolution
                    ? (en ? "\r\niPad uses its native 768×1024 base. Full aspect requires 1.3.34." : "\r\niPad 本体按原生 768×1024 基准。真画幅仅对原版 1.3.34 启用。")
                    : LegacyIpaResolution ? (en ? "\r\nLegacy IPAs keep their native aspect. Full aspect requires 1.3.34." : "\r\n旧 IPA 保持本版原比例。真画幅仅对原版 1.3.34 启用。") : "";
                string display = output == null ? (en ? "Follow internal" : "跟随内部") : output.Replace("x", " × ");
                renderResolutionSummary.Text = modeLabel + (en ? " · Output " : " · 输出 ") + display
                    + (en ? " · Internal " : " · 内部 ") + ResolvedInternalSize(actual, output, follow)
                    + (en ? " · Base " : " · 基础 ") + actual + "×" + legacyNote;
            } catch (InvalidOperationException error) { renderResolutionSummary.Text = DeadSpaceUi.UiLanguage.Translate(error.Message); }
        }
        private object RenderResolutionDiagnostic(out string output, out int scale)
        {
            bool follow;
            ResolveResolution(out output, out scale, out follow);
            int width, height;
            ResolveDisplayBase(output, follow, out width, out height);
            int? reference = null;
            if (resolutionMode == "smart") reference = SmartReferenceHeight(output);
            else if (resolutionMode == "custom" && AutomaticRenderSelected) reference = RenderReferenceHeight();
            int? native = detectedHardware.Height > 0 ? (int?)AutomaticScaleForResource(detectedHardware.Height) : null;
            return new {
                mode = resolutionMode, follow_output = follow && !String.IsNullOrEmpty(output),
                policy = resolutionMode == "native" ? "original_1x" : resolutionMode == "smart" ? "target_output_height"
                    : AutomaticRenderSelected ? "physical_height_or_explicit_output" : "manual_game_scale",
                game_base_width = width, game_base_height = height,
                reference_height = reference, screen_native_scale = native, screen_native_width = native * ResourceBaseWidth,
                screen_native_height = native * ResourceBaseHeight,
                base_width = checked(scale * width), base_height = checked(scale * height),
                fixed_short_edge = FixedShortEdge, supersample_percent = RenderPercent,
                requested_internal_width = RenderPixels(scale, width, height),
                requested_internal_height = RenderPixels(scale, height, width),
                scope = "Requested visible dimensions before host scaling. Runtime allocation is authoritative."
            };
        }
        private static readonly int[] RenderPercentages = {100, 125, 150, 175, 200};
        private readonly ComboBox supersampling = new NoWheelComboBox();
        private static readonly int[] FixedEdges = {480, 540, 720, 900, 1080, 1440};
        private int RenderPercent
        {
            get { int i = supersampling.SelectedIndex; return i >= 0 && i < RenderPercentages.Length ? RenderPercentages[i] : 100; }
        }
        private int FixedShortEdge
        {
            get { int i = supersampling.SelectedIndex - RenderPercentages.Length; return i >= 0 && i < FixedEdges.Length ? FixedEdges[i] : 0; }
        }
        private int RenderPixels(int scale, int axis, int other)
        {
            int edge = FixedShortEdge;
            if (edge == 0) return checked((scale * axis * RenderPercent + 50) / 100);
            int min = Math.Max(1, Math.Min(axis, other));
            return checked((int)(((long)axis * edge + min / 2) / min));
        }
        private readonly ComboBox msaaSamples = new NoWheelComboBox();
        private readonly ComboBox anisotropy = new NoWheelComboBox();
        private void BuildSamplingOptions(Control page)
        {
            AddComboRow(page, "多重采样抗锯齿", 278, msaaSamples, new[] { "关闭", "2× MSAA", "4× MSAA" });
            AddComboRow(page, "各向异性过滤", 324, anisotropy, new[] { "1×", "4×", "8×", "16×" });
        }
        private int SelectedRenderScale()
        {
            if (AutomaticRenderSelected) return AutomaticScaleForResource(RenderReferenceHeight());
            string label = Convert.ToString(scaleHack.SelectedItem);
            int split = label.IndexOf('x'), scale;
            if (split <= 0 || !Int32.TryParse(label.Substring(0, split), out scale) || scale < 1 || scale > 32)
                throw new InvalidOperationException("内部渲染倍率无效。");
            return EffectiveRenderScale(scale);
        }
        private static int ParseScaleIdLabel(string label)
        {
            if (String.IsNullOrEmpty(label)) return 0;
            if (DeadSpaceUi.UiLanguage.EquivalentLabel(label, AutomaticRenderScale)) return 0;
            int split = label.IndexOf('x');
            int scale;
            if (split > 0 && Int32.TryParse(label.Substring(0, split), out scale) && scale >= 1) return Math.Min(32, scale);
            return 0;
        }
        private void SelectRenderScale(int scale)
        {
            scale = EffectiveRenderScale(scale);
            foreach (object item in scaleHack.Items)
                if (item.ToString().StartsWith(scale.ToString(CultureInfo.InvariantCulture) + "x "))
                { scaleHack.SelectedItem = item; return; }
            if(scale<1 || scale>32)throw new InvalidOperationException("内部渲染倍率超出支持范围。");
            string label=scale.ToString(CultureInfo.InvariantCulture)+"x 屏幕预置";scaleHack.Items.Add(label);scaleHack.SelectedItem=label;
        }
        private void ApplyResourceResolutionOptions()
        {
            if (scaleHack == null || scaleHack.Items.Count == 0) return;
            if (pendingScaleId < 0) pendingScaleId = 0;
            scaleHack.Items.Clear();
            scaleHack.Items.AddRange(new object[] {
                AutomaticRenderScale,
                "1x 性能（" + ResourceRenderSize(1) + "）",
                "2x 平衡（" + ResourceRenderSize(2) + "）",
                "3x 清晰（" + ResourceRenderSize(3) + "）",
                "4x 精细（" + ResourceRenderSize(4) + "）",
                "5x 手动（" + ResourceRenderSize(5) + "）",
                "6x 高画质（" + ResourceRenderSize(6) + "）",
                "7x 手动（" + ResourceRenderSize(7) + "）",
                "8x 手动（" + ResourceRenderSize(8) + "）"
            });
            if (pendingScaleId <= 0) scaleHack.SelectedIndex = 0;
            else SelectRenderScale(pendingScaleId);
        }
        private void LoadSamplingSettings(Dictionary<string,string> values)
        {
            int pct;
            Int32.TryParse(Get(values, "supersample", "100"), out pct);
            int fixedPixels;
            Int32.TryParse(Get(values, "render_short_edge", "0"), out fixedPixels);
            int index = Array.IndexOf(FixedEdges, fixedPixels);
            supersampling.SelectedIndex = index < 0 ? Math.Max(0, Array.IndexOf(RenderPercentages, pct)) : RenderPercentages.Length + index;
            string samples = Get(values,"msaa","4"), aniso = Get(values,"anisotropy","4");
            msaaSamples.SelectedIndex = (samples == "8" || samples == "4") ? 2 : samples == "2" ? 1 : 0;
            anisotropy.SelectedIndex = aniso == "16" ? 3 : aniso == "8" ? 2 : aniso == "4" ? 1 : 0;
        }
        private void SaveSamplingSettings(List<string> lines)
        {
            lines.Add("supersample=" + RenderPercent.ToString(CultureInfo.InvariantCulture));
            lines.Add("render_short_edge=" + FixedShortEdge.ToString(CultureInfo.InvariantCulture));
            lines.Add("msaa=" + new[] { "0", "2", "4" }[msaaSamples.SelectedIndex]);
            lines.Add("anisotropy=" + new[] { "1", "4", "8", "16" }[anisotropy.SelectedIndex]);
        }
        private void ApplySamplingSettings()
        {
            Environment.SetEnvironmentVariable("TOUCHHLE_DS_RENDER_SHORT_EDGE", FixedShortEdge.ToString(CultureInfo.InvariantCulture));
            Environment.SetEnvironmentVariable("TOUCHHLE_DS_SUPERSAMPLE", RenderPercent.ToString(CultureInfo.InvariantCulture));
            Environment.SetEnvironmentVariable("TOUCHHLE_DS_MSAA", new[] { "0", "2", "4" }[msaaSamples.SelectedIndex]);
            Environment.SetEnvironmentVariable("TOUCHHLE_DS_ANISO", new[] { "1", "4", "8", "16" }[anisotropy.SelectedIndex]);
        }
    }
}

