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
        private string ResolvedInternalSize(int scale, string outputSize, bool followOutput)
        {
            if (followOutput && !String.IsNullOrEmpty(outputSize))
            {
                string[] parts = outputSize.Split('x');
                int width, height;
                if (parts.Length == 2 && Int32.TryParse(parts[0], out width) && Int32.TryParse(parts[1], out height) && width > 0 && height > 0)
                {
                    int guestWidth = 0, guestHeight = 0;
                    PcRenderResolution.GuestExtentForOutput(width, height, out guestWidth, out guestHeight);
                    // Preview uses the final visible landscape order: the
                    // startup --screen-size keeps guestWidth x guestHeight
                    // (pre-rotation), while the visible canvas is the rotated
                    // guestHeight x guestWidth.
                    return checked(scale * guestHeight) + " x " + checked(scale * guestWidth);
                }
            }
            return ResourceRenderSize(scale);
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
        private void BuildResolutionModeOptions(Panel page)
        {
            int y = 1060;
            var heading = new Label { Text = "分辨率模式（互斥）", AutoSize = false };
            heading.SetBounds(30, y, 300, 24);
            page.Controls.Add(heading);
            RadioButton[] buttons = { modeNative, modeSmart, modeCustom };
            string[] labels = { "\u539f\u5473\u5206\u8fa8\u7387\uff08\u7a33\u5b9a\uff0c\u539f\u751f\u753b\u5e45 1\u00d7\uff09", "\u667a\u80fd\u5206\u8fa8\u7387\uff08\u63a8\u8350\uff0c\u6309\u76ee\u6807\u8f93\u51fa\uff09", "\u81ea\u5b9a\u4e49\u5206\u8fa8\u7387\uff08\u624b\u52a8\u8f93\u51fa\u4e0e\u500d\u7387\uff09" };
            for (int i = 0; i < buttons.Length; i++)
            {
                buttons[i].Text = labels[i];
                buttons[i].SetBounds(30, y + 28 + i * 28, 520, 24);
                if (i == 0) buttons[i].Checked = resolutionMode == "native";
                if (i == 1) buttons[i].Checked = resolutionMode == "smart";
                if (i == 2) buttons[i].Checked = resolutionMode == "custom";
                int index = i;
                buttons[i].CheckedChanged += delegate
                {
                    if (!buttons[index].Checked) return;
                    resolutionMode = index == 0 ? "native" : index == 1 ? "smart" : "custom";
                    ApplyResolutionModeUi();
                    RefreshRenderResolutionSummary();
                };
                page.Controls.Add(buttons[i]);
            }
            customFollowOutput.Text = "\u8ddf\u968f\u8f93\u51fa\u753b\u5e45\uff08\u771f\u753b\u5e45\uff09";
            customFollowOutput.SetBounds(30, y + 28 + 3 * 28 + 6, 420, 24);
            customFollowOutput.Checked = arbitraryAspect;
            customFollowOutput.CheckedChanged += delegate
            {
                arbitraryAspect = customFollowOutput.Checked;
                RefreshRenderResolutionSummary();
            };
            page.Controls.Add(customFollowOutput);
            ApplyResolutionModeUi();
            page.AutoScrollMinSize = new Size(page.AutoScrollMinSize.Width, Math.Max(page.AutoScrollMinSize.Height, y + 160));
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
            BuildResolutionModeOptions(page);
            RefreshRenderResolutionSummary();
        }
        private void RefreshRenderResolutionSummary()
        {
            if (scaleHack.SelectedIndex < 0) return;
            try {
                string output; int actual; bool follow;
                ResolveResolution(out output, out actual, out follow);
                string modeLabel = resolutionMode == "native" ? "\u539f\u5473" : resolutionMode == "smart" ? "\u667a\u80fd" : "\u81ea\u5b9a\u4e49";
                string legacyNote = IpadGuestResolution ? "\r\niPad \u672c\u4f53\u6309\u539f\u751f 768x1024 \u57fa\u51c6\uff1b\u771f\u753b\u5e45\u4ec5\u5bf9\u539f\u7248 1.3.34 \u542f\u7528\u3002" : LegacyIpaResolution ? "\r\n\u65e7 IPA \u4fdd\u6301\u672c\u7248\u539f\u6bd4\u4f8b\uff1b\u771f\u753b\u5e45\u4ec5\u5bf9\u539f\u7248 1.3.34 \u542f\u7528\u3002" : "";
                renderResolutionSummary.Text = "\u6a21\u5f0f\uff1a" + modeLabel + " \u00b7 \u8f93\u51fa\uff1a" + (output == null ? "\u8ddf\u968f\u5185\u90e8" : output.Replace("x", " \u00d7 "))
                    + " \u00b7 \u5185\u90e8\uff1a" + ResolvedInternalSize(actual, output, follow) + " \u00b7 \u500d\u7387\uff1a" + actual + "x" + legacyNote;
            } catch (InvalidOperationException error) { renderResolutionSummary.Text = error.Message; }
        }
        private object RenderResolutionDiagnostic()
        {
            int actual = SelectedRenderScale(), height;
            try { height = RenderReferenceHeight(); }
            catch (InvalidOperationException) { return new { mode = "manual_game_scale", reference_height = (object)null,
                requested_internal_width = actual * PcRenderResolution.BaseWidth, requested_internal_height = actual * PcRenderResolution.BaseHeight,
                scope = "Physical screen height unknown; explicit manual render size preserved" }; }
            int native = AutomaticScaleForResource(height);
            return new { mode = AutomaticRenderSelected ? "screen_even_height" : "manual_game_scale",
                policy = LegacyIpaResolution ? "legacy IPA original guest base; 8x remains available and output stays host-controlled" : "1080p=4x,1440p=6x,2160p=8x; independent of quality and output choice",
                game_base_width = ResourceBaseWidth, game_base_height = ResourceBaseHeight,
                reference_height = height, screen_native_scale = native, screen_native_width = native * ResourceBaseWidth,
                screen_native_height = native * ResourceBaseHeight,
                requested_internal_width = actual * ResourceBaseWidth, requested_internal_height = actual * ResourceBaseHeight,
                scope = "Requested landscape dimensions; backend startup/render events remain authoritative for actual allocation" };
        }
        private readonly ComboBox msaaSamples = new NoWheelComboBox();
        private readonly ComboBox anisotropy = new NoWheelComboBox();
        private void BuildSamplingOptions(Control page)
        {
            AddComboRow(page, "多重采样抗锯齿", 278, msaaSamples, new[] { "关闭", "2× MSAA", "4× MSAA", "8× MSAA" });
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
                "8x 超采样（" + ResourceRenderSize(8) + "）"
            });
            if (pendingScaleId <= 0) scaleHack.SelectedIndex = 0;
            else SelectRenderScale(pendingScaleId);
        }
        private void LoadSamplingSettings(Dictionary<string,string> values)
        {
            string samples = Get(values,"msaa","4"), aniso = Get(values,"anisotropy","4");
            msaaSamples.SelectedIndex = samples == "8" ? 3 : samples == "4" ? 2 : samples == "2" ? 1 : 0;
            anisotropy.SelectedIndex = aniso == "16" ? 3 : aniso == "8" ? 2 : aniso == "4" ? 1 : 0;
        }
        private void SaveSamplingSettings(List<string> lines)
        {
            lines.Add("msaa=" + new[] { "0", "2", "4", "8" }[msaaSamples.SelectedIndex]);
            lines.Add("anisotropy=" + new[] { "1", "4", "8", "16" }[anisotropy.SelectedIndex]);
        }
        private void ApplySamplingSettings()
        {
            Environment.SetEnvironmentVariable("TOUCHHLE_DS_MSAA", new[] { "0", "2", "4", "8" }[msaaSamples.SelectedIndex]);
            Environment.SetEnvironmentVariable("TOUCHHLE_DS_ANISO", new[] { "1", "4", "8", "16" }[anisotropy.SelectedIndex]);
        }
    }
}

