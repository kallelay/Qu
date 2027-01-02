# Changelog

Notable changes to Qu. Dates are when the work landed, not when it was
released.

The format follows [Keep a Changelog](https://keepachangelog.com/), and
versions follow [semantic versioning](https://semver.org/) once 1.0 is
reached; before that, minor versions may break things, and breaking
changes are called out.

## [Unreleased]

## [0.4.54]

### Added

- **Every script in PDF and PNG figures**: Chinese, Japanese, Korean, Arabic, Hebrew, Hindi, Thai and others, in titles, labels and texts. The letters come from the fonts of the computer, and the PDF carries those it needs. Arabic letters join, Arabic and Hebrew run from right to left. `fontfamily("SimSun")` names the font to ask first; the environment variable `QU_FONTS` names a folder of fonts.
- **More commands in formulas**: `\sqrt[3]{x}`, `\binom`, `\dfrac`, `\operatorname`, `\underline`, `\mathbb`, `\hbar`, `\langle`, `\parallel`, `\subset`, `\quad`, `\left(` and some eighty others, which stood in the figure as words. `savefig` names a command that it does not know.
- **Text files of older programs**: `encoding="windows-1252"`, `"gbk"`, `"big5"`, `"shift_jis"`, `"euc-kr"`, `"windows-1256"` (Arabic), `"windows-1255"` (Hebrew), `"koi8-r"` and others, for reading and writing text. `read_csv` and `write_csv` take `encoding=` and `errors=` too; `write_csv(t, path, encoding="utf-8-sig")` is for Excel.
- **A path may begin with a folder of the user**: `read_csv("documents:/table.csv")`, `savefig("desktop:/plot.svg")`, `"~/notes.txt"`, `"temp:/x.txt"`, in every function that takes a path, on every system. `user_folder("cache")` is new, and names from elsewhere (`tempdir`, `homedir`, `expanduser`) say how it is done here.
- `qu help build`, `qu build --help` and `qu help plot` explain one command or one function; `qu help csv` lists the functions about a word.
- `builtins(docs=true)` gives a table of all functions with signature, description and chapter, for a program with a help of its own.
- **Every function has a description**: 69 had none, in the handbook and in `qu help`.
- **Units with their signs**: `0.5 µm`, `4.7 kΩ`, `20 µs`, `25 °C` and `90°` are numbers with a unit, as `0.5 um` or `90 deg`, and `3 µm^2` needs its brackets like `3 um^2`.
- `xlim(4, 0)` and `ylim(5, 0)` turn an axis round. Limits that are no range, such as `xlim(3, 3)`, are told.
- `open_app("app", handler)` and `serve(8080, handler)` take the function without `api=`. It was passed over without a word.
- Every package of Qu and Qu Studio has the file `THIRD-PARTY.txt`, with every library and font that is inside and its licence, and the text of Qu's own licence (`LICENSE-APACHE`). Who gives away a program made with `qu build` puts the file beside it.
- **Text columns also in the checks and explanations**: `cross_val`, `grid_search`, `learning_curve`, `train_test_split`, `permutation_importance`, `shap_values`, `partial_dependence` and `lime_explain` take a table with text for `gradient_boosting_model`. `partial_dependence(m, t, "town")` takes the name of a column.
- **`read_csv(path, types={id = "text"})` says what a column is to be**: `"text"`, `"number"`, `"bool"` or `"auto"`, for the columns that need it or, as `types="text"`, for all. `parse_csv`, `csv2json` and `csv2xml` take all options of `read_csv`.

### Changed

- **Larger type in figures**: the numbers on the axes and the legend have 6.1 pt and not 4.6 pt in a figure of the normal size, the labels of the axes 6.8 pt and not 5.1 pt, the title 7.5 pt. In a grid of panels they are a little smaller. `fontsize(...)` sets sizes of your own, the themes for print keep theirs, and a figure saved as `.qufig` keeps the sizes it was saved with.
- **Windows of Qu programs open faster**: a small page in half the time, larger programs with many files about 0.5 to 0.8 s earlier. On a PC with Windows, most of the start was a search for a proxy server that happened before the first page, about 0.9 s at every start; the window now leaves that to Windows itself. The files of a page come over connections that stay open, also while the program computes, and a file that has not changed is not sent again. One that a function is writing is sent when the function is done. The window is on the screen before its page is ready.
- **`gradient_boosting_model` is new inside**, in the way of LightGBM: values sorted into bins, and trees that grow leaf by leaf. It takes more than two classes, missing values, text columns of a table and `categories=`, stops by itself with `early_stopping=true`, and has `loss="absolute"`, `"quantile"` and `"poisson"`. `max_depth` has no limit by default; `max_leaves=31` limits a tree. `method="exact"` keeps the way of v0.4.53.
- **`savefig("plot.png")` needs nothing else any more.** Qu draws the picture itself, on every system; until now it asked for the PDFium library, which had to be fetched by hand.
- `image_regions(lab, pixel_size=0.5)` and `image.regions(lab, pixel_size=0.5)` need `unit=` too: the values were scaled, but the columns were still called `_px`. So does `draw_scale_bar`, whose label said pixels.
- A pixel size and a scale bar may carry their unit: `image_regions(lab, pixel_size=0.5 um, unit="um")`, `draw_scale_bar(img, 10 um, pixel_size=0.5 um, color="white")`. Such a size was taken in metres before.
- `casefold` agrees with Unicode for every letter: `ẞ` is `ss`, and the Greek `ς` is `σ`.

### Fixed

- **The room around the entries of a legend is the same on all four sides**, in every size of type; above and below it was up to three times as wide as at the sides. `legend(padding=2)` widens it on all sides, a long title of the legend no longer runs over its frame, and a legend with `columns=` is only as wide as its entries.
- **A legend covered curves that have no point under it**, such as a limit from one end of the plot to the other, or bars that are higher. It now looks for the place that covers no line and no bar, takes more columns where that helps, and stands outside of the plot if nothing is free.
- In `theme("dark")` the legend was a white box, and the numbers on bars and the title of a pie could not be read.
- The words of a legend, the numbers on bars and some titles were dark red in the PNG and the PDF, and not grey.
- A long label of an axis ran over the edge of the figure, and the label of the left axis stood on wide numbers.
- Long names below an axis lay on each other. They become a little smaller, stand at an angle, or every second one is left out.
- `bar(..., values=true)`: the number on the highest bar was cut off by the frame. With `ylim(0, 1)` and a bar near 1 the number stands in the bar.
- `pie` and `donut` with a list of names, `pie([30, 20, 50], ["a", "b", "c"])`, wrote the whole list on the first slice. More names than values are an error.
- `pie` and `donut` with a negative value drew shares that do not add up to 100 %, and with a missing value "NaN%". It is an error that names the value.
- Long names of rows and columns in `corr_heatmap` ran out of the figure. The names get the room they need.
- A legend larger than its panel is set smaller, and one below the plot with many entries takes more columns.
- Names in a `pie` or `donut` ran over the edge or lay on the next slice. One that does not fit into its slice now stands beside the pie.
- The names of a `spiderplot` stood half in the chart.
- A curve with an empty name, `label=""`, had a line without words in the legend.
- **A formula inside a fraction or a root lost its indices and accents**: `\frac{\hat Z - Z}{Z}` was drawn as (Z − Z)/Z, `\frac{x_1^2}{\alpha_0}` as x12/α0, and `10^{x^2}` as 10 to the power of x2, in every format but `.tikz`. Figures with such labels are worth saving again.
- Formulas: a dot, a tilde or an arrow stood behind its letter and not over it. In an SVG a hat was a bar, and the text after an exponent stood below the line. `\frac{a}{b}c` is (a/b)c and not a/bc, `\sin\frac{x}{2}` is sin(x/2) and not sinx/2, `c/\frac{a}{b}` is c/(a/b), and the bar of a root is one line.
- Formulas: a command without braces around it lost what belongs to it: `R_\mathrm{ct}` was R{ct} on one line, `x^\frac{1}{2}` was x/{1}{2}, and `\sqrt\frac{a}{b}` was √/{a}{b}.
- A dollar sign in a label: `\$5` showed the backslash, a single `$` was left out, and "$5 and $6" became a formula.
- `"$\\hat Z$"`, with two backslashes, became a line break in the `.tikz`, and `\\hat\\theta` lost its hat in the other formats. Two count as one.
- An axis far from zero with small steps, such as seconds since 1970, had the same number at every tick. The part that all have in common now stands once at the end of the axis, as `+1.7×10⁹`. Values below 1e-9 were "0" on the right axis, at bars, and in heat maps and contours.
- **A tick could have the number of another place**: in a small panel the ticks at 0, 1.5 and 3 were labelled 0, 2 and 3, and those at 9.5, 8.5, 7.5 were 10, 8, 8. Every number now says where its tick is. The same on a log axis that covers less than a third of a decade: it has round numbers, and not 11.2 with the label 11.
- A log axis at the top or at the right had its ticks at odd places, such as 3.16, and the label 0 for a value that is small beside the others.
- The number on a bar, a contour line or a cell of a heat map has three digits: 0.0015 was 0.002.
- The numbers of an axis at the top lay on each other when they were long, and "×10⁶" of the left axis on the first of them. The label of a right axis stood on its numbers in larger type.
- A legend outside of the plot covered the title at the top, and the numbers and the label of a second axis at the right.
- A legend outside of a small panel of `subplot` covered the plot or the `zoom_inset` beside it.
- `zoom_inset` with a region far outside of the axes wrote a file of many megabytes. With a heat map, a pie or a spider chart it left a white space; `savefig` now says that they have no inset.
- A long title in `theme("publication")` ran over the edge of the page: its bold letters are wider than the ones that were measured. So did every long title of a heat map, an image, a pie and a spider chart.
- A page with more than five frames that use `qu.call` waited for ever: each frame held one of the six connections that a browser opens. They now share one.
- On a PC without any browser, `open_app` and `Frame` waited for ever on Linux and macOS. It is an error now.
- A file that is inside a program of `qu build` but is read by its plain name: the message, and a note of `qu build`, now say that `program_file` finds it.
- The list of `qu help` showed the second lines of a command as if they were commands.
- `read_csv` made the number 7 of `007`, and a rounded number of a serial number with more than 15 digits, without a word. A note now names the column and says how to keep the texts.
- `qu build` right after a run of the same program could stop with "access denied", because Windows still held the old file. It waits up to 5 s for it.
- A row of a tab-separated file whose first cells are empty was taken for a comment or an empty line, and left out.
- `json2csv` and `json2xml` refused rows with `true`, `false` or `null` in them.
- `remove_dir` and `rename_file` refuse the folders of the user themselves (home, documents, ...).
- `serve`: a request with two different lengths, or with a space before the colon of a header, is refused; servers that read such a request in different ways can be made to miss one.
- An image in a figure (`imshow`) was missing in the PDF and the PNG, with the words "image omitted" in its place.
- `heatmap` of a large matrix: the numbers in the cells lay on each other and covered the colours. They are written when all of them fit, up to about 20 columns; `numbers=true` and `numbers=false` decide it. Names of rows and columns no longer lie on each other either.
- A line that goes far beyond the axes, such as `plot([0, 1e8], [0, 1e8])` with `xlim(0, 1)`, had a wrong slope in the PDF and the PNG, or was not there at all.
- `figure_background("black")`, a name or a short `#123`, was left white in the PDF and the PNG, and every colour in the `.tikz`. A name that is no colour is an error with the nearest one.
- A character that the fonts of Qu do not have, such as `電`, became `?` in the PDF and the PNG without a word. It is drawn now, and one that no font of the computer has is named in a warning.
- `qu run x.qu --emit-figure plot.png` wrote an SVG into the file.
- A PDF with `fontfamily("times")` or another font that Qu does not carry, and a Greek letter or a formula in it, had unreadable labels.
- `figure_background` with transparency was not transparent in the PDF and the `.tikz`. A PNG has no transparency; the colour is mixed with white there.
- **Options given by place were ignored**: `hexdump(b, 8)`, `pad_bytes(b, 4, 255, "left")`, `find_hex(b, "ff", 10)`, `bytes_read(p, 100, 20)`, `accuracy(y, p, 0.9)`, `bootstrap_ci(y, p, "mae")`, `residual_acf(r, 2)`. They count now, and one argument too many is an error, for 54 functions about bytes, text, JSON and scores. The same arguments work by name, `kfold(10, k=3)` too.
- **Missing values in scores**: `accuracy` counted `nan` as class 0, and `roc_auc` and `conformal` gave a number that meant nothing. It is an error that names the place. So is a label other than 0 and 1 in `brier`, and a frequency `nan` in `impedance` and `circuit_impedance`.
- `similar("a", "b", metric="dice")` was 1.
- `glob(folder, pattern)` passed over the pattern, and `glob` over `contains=`, `size=`, `filter=` and `recursive=`.
- `time_to_sample(s, 20 mV)` took millivolts for milliseconds.
- `lime_explain` with a missing value in the data or in the row gave `nan` for every weight, or an error for models that take no gaps.
- Texts with the line ends of Windows: `indent` and `dedent` changed `\r\n` to `\n`, `line_set` and `line_insert` mixed the two, and `line_at` gave the `\r` with the line.
- `json_delete` changed the order of the keys that stay; `json_set` wrote 0 for a missing value inside a vector, now `null`.
- `apply_edits(s, [[0, 6]])`, only deletions, was an error.
- `exit(code=4)` ended with 0, and so did a misspelt option of `exit`. `setenv` and `unsetenv` with an impossible name stopped Qu past every `try`.
- `file_info(path).is_symlink` was never true.
- `indent(s, with=2)` put the digit 2 before the lines; `strip_ansi` left the letter of a character set.
- A `.7z` with a password could not be opened, and of a `.zst` with several parts only the first was read. Encrypted PDF files of MuPDF are read.
- Excel: a text such as `_x0041_`, or one with control characters, comes back as it was written.
- `zoom_inset` on an axis that runs the other way was mirrored.
- `draw_scale_bar` drew a bar of one pixel; it is 4 pixels high, as the handbook says, unless `thickness=` is given.
- `kfold(10, "a")` and `kfold(10, 2.5)` chose a number of folds on their own. It is an error.
- Greek letters and symbols in a PDF can be searched and copied.
- `word_wrap` and the long title of a figure break a Chinese or Japanese text into lines; it has no spaces. A table with such text is printed in straight columns.
- `zoom_inset(..., outside=true)` drew no inset.
- The line in a `zoom_inset` ends at the border of the box. It stopped at the last point inside, and ran straight across where the curve leaves the box for a while. `clip=false` is the old way; `clip=true` was wrong on log axes and lost lines of very small values.
- Labels with accents in a PDF in Helvetica (`fontfamily("Arial")`) stood a little beside their place.
- A control character in a text for an Excel, Word or PowerPoint file, such as a page break from a PDF, made a file that does not open, or was left out without a word. It is an error that names the character and the cure, in every function that writes a text.
- `glob` spoke of `list_files` in its errors.

## [0.4.53]

### Added

- **Statistical tests in one call**: `ttest(a, b)`, `anova(a, b, c)`, `compare_groups`, `ranksum`, `signrank`, `kruskal`, `levene`, `shapiro`, `kstest`, `chi2test`, `fisher_exact` and `corr_test`. Each gives a record with `p`, `significant`, the size of the effect and the name of the test. Units stay, and a missing value is an error, not a row left out in silence. `adjust_p` corrects the p-values of many tests, and `bootstrap(x, median)` gives limits for any number computed from data.
- **A condition selects and assigns in a matrix**: `M[M > 4]`, `M[M > 4] = 0`, `where(M > 4)`. These were errors. `ind2sub(M, argmax(M))` says in which row and column the largest element is.
- **`axis=0` and `axis=1` for 35 more functions**, among them `sort`, `cumsum`, `diff`, `any`, `norm`, `percentile`, `filter`, `smooth` and `fft`; `sum` and `mean` take it for complex matrices, too.
- **Rows, columns and cells of a table in brackets**: `t[t.v > 1]`, `t[0:9]`, `t[["a", "b"]]`, `t[t.v > 1, "name"]`, `t["max temp"]`; and writing, `t[isnan(t.v), "v"] = 0`.
- **`join(a, b, "id")` brings two tables together by a key**, with `how="inner"`, `"left"`, `"right"`, `"outer"` or `"anti"`. A note says when no row agrees, or when rows are multiplied.
- **`pivot` and `melt`** turn a long table into a wide one and back; `rename`, `dropna`, and for tables also `vstack`, `hstack`, `append`, `unique`, `distinct` and `fillna`. `[a; b]` puts one table below the other.
- **`group_by_agg` groups by several columns and computes several numbers at once**: `group_by_agg(t, ["day", "site"], {low = ("temp", "min"), high = ("temp", "max")})`, with your own functions, too. `sort_by` takes several columns, each with its direction.
- `table([{a = 1, b = "x"}, ...])` from records, `table(M, ["a", "b"])` from a matrix.
- **Parts of parts are written directly**: `r.x[1] = 5`, `dots[2].x += 1`, `t.v[t.v > 9] = 9`, `d["a"][0] = 1`, in any depth. These were errors, and the way round them was to take the part out, change it and put it back.
- **A table column made from a condition stays true/false**: after `t.hot = t.v > 1`, `t[t.hot]` picks the rows. It was stored as 1 and 0.
- **CSV files with texts in quotes**, as spreadsheets write them: `"Smith, J"`, `"he said ""hi"""`, line breaks inside. `read_csv` stopped at them or kept the quote characters; `write_csv` puts quotes where they are needed.
- **Counting and grouping**: `histcounts` (a histogram as numbers), `crosstab`, `accumarray`, and `mean(x, weights=w)`.
- **`distances(X, Y)`** between points with nine measures or your own function; `linkage` and `dendrogram` show how clusters merge, `agglomerative(X, height=2)` cuts the tree at a distance.
- `mean` and `sum` of complex matrices, and `filter`, `filter_ba`, `filtfilt` and `sosfilt` of complex values.
- `filtfilt(b, a, x)` with coefficients, as `filter(b, a, x)`.
- `qqplot` (is it normal?), `corr(x, y, method="spearman")` and `"kendall"`, `integral3`, `blkdiag`, `magic`, `hadamard`, `sub2ind`, `ind2sub`.
- **`qu build` puts the whole program into one file.** The page of `open_app` and the files of `program_file("data/table.csv")` go in by themselves, others with `--with`. What cannot be taken in is said.
- **`qu build --icon --name --version`** give the program its own icon, and the name and version that Windows shows.
- **`qu build --target linux`** makes a program for another system: Linux (also arm64 and static) and Windows, each from the other. The `qu` of that system comes from the release of the same version, or from a file with `--qu`.
- **`program_file`, `program_folder` and `user_folder`**: the files that belong to a program, the folder it lies in, and the folders of the user (`user_folder("documents")`, `user_folder("settings")`).
- **`predict(X, proba=true)`: how sure a classifier is.** For `logistic_model`, `naive_bayes_model`, `lda_model`, `qda_model`, `knn_model`, trees, forests, boosting, `quick_mlp` and `gmm_model`. Two classes give one number per row, ready for `roc_curve`; more give a column for each entry of `m.classes`, and `gmm_model` one for each group. An SVM gives its distance to the boundary with `decision=true`.
- **`logistic_model` takes any number of classes**, not only two, and `svr_model` has `kernel="rbf"` and `"poly"` for curves.
- **`quick_mlp(X, y)` learns labels**: with `y = [0, 1, 1, 2, ...]` or `kind="classification"`, `predict` gives labels and `score` the share that is right. `kind="regression"` keeps them as numbers.
- **`gaussian_process(X, y)` finds its length scale, height and noise itself.** `length_scale=`, `sigma_f=` and `noise=` set them, `optimize=false` keeps the ones given.

### Changed

- **`group_by_agg`: `"std"` divides by n - 1**, as the function `std` does; it divided by n. `"count"` counts the cells that are not missing. A column of numbers that names the groups stays a column of numbers; it became text.
- `sort_by(t, "v", descending=true)` keeps the order of equal rows; it turned it round.
- `[a; b]` of two tables is one table. It was a list of the two.
- **A misspelt option of a table function is an error**: `join(a, b, "id", hwo="outer")`, `append(t, row, zzz=1)`. So is one argument too many. Both were ignored.
- `std` and `var` of a single missing value are missing; they were 0.
- `isnan(M)`, `isinf(M)` and `isfinite(M)` of a matrix give a matrix of 0 and 1, not a flat mask. `M[isnan(M)] = 0` works as before.
- **A program made with `qu build` shows only the page that it carries**, not one that lies beside it. For that one write `open_app(path_join(program_folder(), "app"))`.
- An error in a program made with `qu build` names the script and the line, as `qu run` does.
- **`qu build` replaces only a program.** `-o data.csv` or `-o script.qu` overwrote that file. A script or a module with a mistake in it is reported before anything is written.
- `exit(3)` ends a program made with `qu build` with the code 3. It was shown as an error.
- **`logistic_model` has a penalty, `l2=1`**, as in scikit-learn; `l2=0` turns it off. The coefficients differ a little from those of 0.4.52. `svr_model` finds its answer by itself: `learning_rate=` and `n_iter=` change nothing any more, and a note says so.

### Fixed

- **Explanations look up columns by name, too**: `shap_values`, `lime_explain`, `partial_dependence` and `permutation_importance` with the columns in another order, and pipelines. A column that is missing is an error that names it.
- **`sort_by` of a column with a missing value ended the program.** Missing cells come last now.
- **`group_by_agg` with a misspelt aggregate gave a column of `nan`**, without a word. It is an error that lists the names.
- `group_by_agg` put numbers into one group that agree in six digits only.
- **`M[:] = B` and `M[0:3] = B` with a matrix `B` put the elements in the wrong places**, rows for columns. `M[0:1, 0:1] = B` was right.
- **A part of a condition picked the elements 0 and 1**: with `c = M > 2`, `x[c[:, 0]]` read the numbers of the first column as places. It selects now.
- `inverse_transform` of a scaler read a table by the places of its columns, not by their names.
- `logsumexp([nan])` was `-inf`.
- **`read_csv` wrote numbers in a column of texts anew**: `007` above `abc` became `7`. The cells stay as they are written.
- `read_csv` of a file with carriage returns alone, as old programs write them, gave a table without rows; the mark that some programs put in front of a file became part of the first name.
- **`hist` counted missing values (`nan`) in the first bin.** It leaves them out now and says how many.
- `sum(M, 1)`, `max(M, [], 1)` and `fft(M)` say how Qu writes it: `sum(M, axis=0)`.
- **A model that learned from a table took the columns of the next table by their place.** With the same columns in another order `predict` gave wrong numbers without a word. Columns are found by their names now, others may stand beside them, and a missing one is an error.
- **Models did not learn from columns of different size.** With columns such as 0.001 and 5000 beside each other, `svr_model` gave numbers far from the data, `svm_model` with a curved kernel put nearly all rows into one class, `quick_mlp` could miss the target by thousands, and `gaussian_process` never fitted its length scale. They bring the columns to one size inside now, and the model still takes and gives the original units. On 14 data sets SVM, SVR and logistic regression agree with scikit-learn on scaled columns to 3 decimals, one set of 14 to 0.002.
- **`cross_val` with `metric="roc_auc"` or `"brier"` scored the labels, not the probabilities**, so the value was too low.
- **`naive_bayes_model` with a column that is constant in one class** gave that column all the weight. `smoothing=` sets the share of the variance of the whole column that is added.
- **A missing value in the data of `tree_model`, `random_forest_model` or `naive_bayes_model` could end the program**, or spoil the model without a word. It is an error now that names the row. A new row with a missing value gets `nan` from `predict`; it got a label like every other row. `relu(nan)` is `nan`, not 0.
- **`tree_model` and `random_forest_model` rounded the labels**: with 0.5 and 1.5 they answered 1 and 2.
- **`lda_model` with columns of very different size** left the smaller column out (accuracy 0.72 instead of 0.93 in a test with sizes 0.001 and 1000).
- **`gradient_boosting_model` hardly learned a rare class.** Its leaves are the ones of Friedman (2001) now. `n_trees` is 100 when it is not given, here and in `random_forest_model`.
- **`grid_search` could name a setting whose score is `nan` as the best one**, if it came first.
- **Trees, forests and boosting learned nothing from a small target**, such as a current in microamperes given in amperes: a gain below 1e-12 counted as none. They also learn a balanced `a xor b` now, where the first question alone gains nothing.
- **`knn_model`, trees, forests, boosting and `quick_mlp` averaged the labels -1 and 1.** They are classes now, and other targets with a few whole numbers, such as 3 and 7, get a note. `cross_val`, `grid_search` and `learning_curve` decide by the metric and by the whole target, not by each fold.
- **`lda_model` and `qda_model` took a constant column such as 0.3 for a real one**, because of its rounding errors.
- **`knn_model` with a missing value could end the program**; it and `dbscan` name the row now.
- **`gmm_model(...).log_likelihood` is the number that the handbook promises**; the values of every step are in `log_likelihood_history`.
- **`gaussian_process` learned nothing from exact data**, such as the results of a simulation: the search for its parameters failed without a word and kept the values it had begun with. The cause was in `minimize` with `method="lbfgs"`, which could give back a point worse than its start; it does not any more.
- **More training ruined the network of `quick_mlp`** when the columns were not of size 1. `m.fit(X, y, epochs=50)` goes on where `quick_mlp` ended, also for labels.
- **A second `.fit` forgot the loss and the optimizer of `compile`** and went on with the mean squared error and `sgd`.
- `metric=` of `cross_val`, `grid_search` and `learning_curve` no longer turns a classifier into a regression that the fit function trains on labels of its own.
- `gaussian_process`: the variance of a row with a missing value is `nan`, not 0, which means certain.
- **`pdf.from_html(src, width=, height=)` for a page with an `@page` rule of its own**: the figure could sit 0.25 mm too low, or be shrunk or turned without a word. The size that you ask for counts now, and so does `margin=`.

## [0.4.52]

### Added

- `contains(d, "key")` for a dict and a record, `maximum(x)` with one argument, `to_float` and `to_int` of a vector with one value; an unknown field of a spectrum or a signal names the ones that exist.
- **One new point may be a plain vector**: `model.predict([2, 3])` for a model of two features, with every model.
- **`init=`, `n_init=` and `max_iter=`** for `kmeans`, `kmedians_model` and `kmedoids_model`, and the field `inertia` to compare different `k`.
- **A table of numbers goes where a matrix goes**: `kmeans(t, 3)`, `random_forest_model(t.drop("y"), t.y)`. `t as matrix` gives the matrix itself; a column of text is named in the error.
- **18 functions you know from MATLAB and NumPy**: `isin`, `union`, `intersect`, `setdiff`, `shuffle`, `randperm`, `choice`, `roll` (`circshift`), `cummax`, `cummin`, `searchsorted`, `bincount`, `unwrap`, `sinc`, `deg2rad`, `rad2deg`, `nextpow2`. 46 more names (`prctile`, `movmax`, `lsqcurvefit`, `dblquad`, `isnumeric`, ...) are answered with the Qu form.
- **`curve_fit` takes a model with one argument per parameter**, `(x, a, b) => a*x + b`, as SciPy does.
- **An error in Python or MATLAB style shows how Qu writes it.** `for k in 1:3:`, `x++`, `y(1)`, `np.zeros(3)`, `num2str(3)`, `None` and about 150 other habits are answered with the Qu form.
- **More of what you know from MATLAB and SciPy works as it is**: `butter(4, 0.3, "high")` and the other filter designs, `filter(b, a, x)`, `reshape(x, 2, -1)`, `zeros((2, 3))`, `sort(x, "descend")`, `2 \ x`. Also `x[1 to 3]`, `x[0 to end step 2]`, `dict(a=1, b=2)`, and a list that grows from `[]` with `append`.
- **Every documented argument can be given by its name.** `linspace(0, 1, n=5)`, `zeros(rows=2, cols=3)`, `spectrogram(x, nfft=64, hop=32, fs=10)` and `normcdf(1, mu=0, sigma=2)` were errors for functions that take these arguments by place. A gap (`savgol(x, order=2)` without the window) is an error that shows the order.
- **`trapz(y, x=t)`**, and the same for `cumtrapz` and `simpson`, as NumPy writes it.
- **`read_text`** is `read_all_text`, to go with `write_text`; **`eye(2, 3)`** makes a rectangular matrix, and `eye("a")`, which gave an empty one, is an error.
- **A sum has its answer while you type it.** At Qu Studio's `qu>` prompt, `0.93*43` shows `= 39.99` before Enter, with the variables of the session (`x*2`, `4.7 kohm * 2 mA`); a click copies it with all its digits. The same in the command palette (Ctrl+Shift+P), where Enter copies.
- **`qu 0.93*43` in any terminal prints 39.99.** `qu eval "0.93*43"` does, too; it printed nothing.
- **`qu` alone opens the prompt, and it answers while you type.** `0.93*43` has `= 39.99` beside it before Enter, an open call shows its arguments, Tab completes names, and the arrow keys bring back earlier lines, also those of the last session. `qu` alone printed the list of commands, which is `qu help`.
- **QuFast, a small calculator that stays open beside your work**: `qu qufast.qu` in `engine/examples/window`. The answer appears while you type, Enter copies it, `*2` goes on with it, and earlier sums can be used again. It is 26 lines of Qu and one page.
- **Qu Studio: Review** lists possible mistakes of a script with AI: the line, what goes wrong, and the correction where there is one. What Qu finds itself is in the list and marked. A finding about lines that are not in the file is left out.
- **Qu Studio: Make faster** looks with AI for a quicker way to the same results. Qu measures each line, the model rewrites, and Qu runs both versions. A version with other results is never offered.
- **`qu compare old.qu new.qu`** runs two versions of a script and says whether results, figures and written files are the same, and which one is faster.
- **`qu run --profile` shows the time of each line**, next to that of each function.
- **`t.write("data.csv")`** writes a table. It printed the table and the file name.
- **`calculate(text)`** works out a sum given as text, with units and the variables in sight, and runs nothing else: no files, no programs, no own functions. `default=` is the answer for a text that is no sum.
- **`qu check file.qu`** finds mistakes without running the script: unknown functions, options that a function does not have, variables that are never set. `--json` gives the list to other programs.
- **`(t, y) => -2*y`**: a function written in place can have several parameters, or none. Only `x => ...` and `(t, y) := ...` worked.
- **A program with its own window has no console window beside it.** `qu build` sees `open_app` or `Frame` in the script; `--console` keeps the console, `--no-console` takes it from any other program. An error at the end is shown in a message window. (Windows)
- **`open_app(..., single=true)`**: starting the program again brings its open window to the front instead of opening another one. (Windows)
- **AI in Qu Studio works with models on your own PC.** Ollama and LM Studio are found on their own; Anthropic, OpenAI and any server with an OpenAI-style address can be added. Answers appear while they are written and can be stopped, Qu-bot remembers the conversation, and there is a daily limit. AI stays off until you switch it on.
- **Suggestions while typing in Qu Studio**: grey text behind the cursor when you pause, Tab accepts it. Qu checks each one first and drops those with a function or option that does not exist.
- **Qu checks the code that an AI writes.** What does not exist goes back to the model, which corrects it up to twice; what is still wrong is shown above the suggestion. The model is also told the call forms of the Qu functions that fit your request.
- **AI Assist (Ctrl+I) explains code, adds comments and writes tests**, for the selection or for the file. Add comments refuses an answer that changes the code itself.
- **Qu Studio helps while you type**: completion with your own names and the most used functions first, the arguments of the open call, the description of a function under the mouse, and wavy lines under functions, options and names that do not exist.
- **`open_app(folder, api=handler)` gives a Qu program a window of its own.** The folder's `index.html` is the surface, a Qu function does the work, and the script goes on when the window is closed. The page calls Qu with `await qu.call("name", data)`; `page_send("event", value)` reaches it with `qu.on(...)`. No port, no server to stop, nothing to install; only that window can use the program. On Windows the window is the web view that is part of the system (WebView2), so no browser is started; on macOS and Linux an installed Edge, Chrome, Chromium or Brave shows it.
- **`Frame(...)` opens a window by itself.** A script with sliders, buttons, fields and plots runs with `qu file.qu` and in a program made with `qu build`; only Qu Studio showed such a form. `w.value` reads what the user has entered, `w.text = value` changes a property, `on(...)` takes a function, and `every` timers run while the window is open. The new chapter Windows & Forms describes both kinds of window.
- **A handler can answer anything**: `http_file(path)`, `http_reply(body, type=, status=, headers=)`. It was JSON with status 200 or 500 only.
- **`stop_server()`** ends a running `serve` or `open_app` after the current answer, and `exit()` in a handler ends the program. `exit()` was answered as an error and the server ran on.
- **`every` and `after` timers run while `serve` waits.** They did nothing.
- **`serve(max_body=n)`** changes the 1 MB limit of a request.
- **`pick_file()` and `pick_folder()`** ask for a file or folder with the dialog of the system. `types=`, `save=true`, `many=true`, `name=`, `folder=`, `title=`.
- **`pdf.from_html(page, width=, height=)`** prints a web page, a file or HTML text as a PDF of exactly that size. On Windows the web view of the system draws it, on macOS and Linux an installed browser.
- **`savefig("figure.png", dpi=200)`** writes a figure as PNG, with its real size in the file. It was an error.
- **A form can have a canvas**: `c = f.add("canvas")`, then lines, rectangles, circles, text, pictures and outlines with `c.add(...)`. Each is moved and changed like a widget, and `on("drag", ...)`, `"down"`, `"move"`, `"up"`, `"double"`, `"wheel"` and `"key"` say what the mouse does. `w.remove()` and `c.clear()` take things out.
- **`p.draw()` shows any figure in a form**: whatever `plot`, `semilogx`, `legend` and the others have drawn. `p.on("click", ...)` gives the place in the units of the axes.
- **`run_script("plot.qu")`** runs another Qu script, or text with `code=`, and returns its output, its error and its figures. Nothing is shared between the two. The second Qu stays open, so running a small script again takes milliseconds.
- **`figure_data()`** returns the curves of a figure as data: values, names, colours, line styles, limits. It also reads a `.qufig` file.
- **`process_write` and `process_read_line`** talk to a running program line by line; start it with `process_spawn(..., stdin=true)`.

### Changed

- **An argument of the wrong kind is an error, never the default.** `quantile(x, "0.9")` was the median, `linspace(0, "a", 5)` ended at 1, and `seed("a")` was `seed(0)`. A count is a whole number from 0 on: `max_depth=-1` was a tree without a single split.
- **A position in a list of positions is checked like a single one.** `x[[-1]]` was the first element, and `x[[-1]] = 5` changed it. In `x[::2]` the step seemed to be read and was not; it is an error that names `x[0:2:end]`.
- **`rand(0)` is empty**, and so are `randn`, `uniform`, `normal`, `randi`, `poisson`, `exponential`, `binomial` and `chisquare` with a size of 0. They gave one number.
- **`flip(M, axis=1)` reverses the columns**, as `axis=` counts from 0 in every other function. It reversed the rows, like `axis=0`. `dim=1` and `flip(M, 1)` still mean the rows.
- **Two cutoffs for a low-pass or high-pass filter are an error.** `butter(2, "low", [0.1, 0.3], 2)` used the first and dropped the second.
- **`reshape([1, 2, 3], 0, 3)` and `rot90(M, 1.5)` are errors.** The first threw the values away, the second turned once.
- **`rand(rows=3, cols=2)` gives a 3 by 2 matrix.** It gave a single number: `rand` and `randn` ignored named arguments without a word.
- **An option that a function does not use is an error, also `seed=`, `axis=` and `dim=`.** `fft(x, seed=3)`, `upper("a", dim=3)` and `linspace(0, 1, 3, axis=1)` ran as if it were not there.
- **`ablation_study`, `cv_stability`, `rfe`, `mrmr` and `astar_mrmr` tell a continuous target from classes.** Without `kind=` every target was taken as classes, and a continuous one scored zero for each feature. A misspelt `kind=` is an error.
- **`qu script.qu data.csv` gives `data.csv` to the script** (`argv()`); it was dropped unless a `--` stood before it. An option that `qu` does not know is an error: `qu x.qu --sandbx` ran the script without the sandbox.
- **Before anything goes to an AI service that is not on your PC, Qu Studio shows the exact text and asks.** The AI settings list every request of the session with its full text. The cloud models of Ollama count as such a service.
- **API keys are kept in the key store of the system**, no longer in a plain file. Keys from an older version are moved there. The built-in small model, which never worked in a released Studio, is gone.
- **`nnls` gives the solution for data of any size.** Very small or very large numbers (1e-250, 1e200) gave `x = 0` without a word, and columns that are nearly alike stopped the search early. When its own limit of steps is used up it now says so.
- **`read_input` typed into `qu repl` reads the next line.** The REPL hung.
- **`process_kill` also gets through while a `process_write` waits** for a program that does not read.
- **`stdin=none` sends nothing.** It sent the word `none`; a list sent its printed form and is now an error.
- **`process_poll` and `process_wait` no longer wait for a program that the started one left running.** They came back only when that program ended too.
- **`process_kill` from another worker works while a `read_line` waits for the program.** Both waited for ever.
- **`process_read` keeps a character whose bytes arrive in two parts.** It came out as two replacement characters.
- **`exec(..., [args], shell=true)` is an error.** The arguments were dropped. A `timeout=` that is no number is an error too; it meant no time limit.
- **A binary upload to `serve` arrives as bytes** (a vector of 0-255). It arrived as damaged text.
- **`serve` refuses handler requests made by another web site** (403). Any page open in the browser could send them.
- **PNG files are compressed.** `save_image` wrote them uncompressed.
- **A form refuses a value with the name of the property that is wrong**, and plots in it also take a matrix of one row or column.
- **A form refuses a property that the widget does not have**, and names those it has. `title=` on a label did nothing.
- **A list in a form without `value=` stands at its first option** for the program, too. Its `value` was `""`, while Studio showed the first option.
- **The plot of a form takes NaN as a gap** in `x=` and `y=`. It was refused.
- **A server or window keeps the newest 100 figures of its functions.** Each `figure()` in a handler stayed in memory until the program ended.

### Fixed

- **`length()` of a result with fields was 0**: `length(findpeaks(y))` read as "no peaks". It is an error now that names the fields.
- **`--profile` counted a function that calls itself once for every level.** `fib(20)` took 1292 % of the time of the script.
- **Points that are `nan` are named by `curve_fit`**, with the way to leave them out.
- **`append(r, x)` on its own line did nothing without a word**, the most frequent mistake of people who come from Python. A note says so once and shows `r = append(r, x)` and `@r.append(x)`; `qu check` and the editor mark it before the script runs. The same for `sort`, `reverse`, `insert`, `replace` and their relatives.
- **A model trained on scrambled labels without a word** when `y` was written `[zeros(60); ones(60)]`: that is a matrix of two rows, and it was read as 0, 1, 0, 1, ... Every function that takes `X, y` now says so and shows `[a, b]`.
- **`kmeans` often found wrong groups.** It started from random rows and tried once: on 200 data sets with three clearly separate groups, 182 came out wrong. `kmeans`, `kmeans_centers`, `kmeans_model`, `kmedians_model`, `kmedoids_model` and the start of `gmm_model` now begin with k-means++ and keep the best of 10 starts; on 18 data sets the sum of squares is that of scikit-learn 1.8 with 10 starts, or within 0.6 %. For `k = 1` the centre is the mean (it was a random row), and a row with nan is an error (it went to group 0). Labels can differ from before: they are numbered in the order of the first row of each group.
- **`curve_fit` said "converged" far from the minimum when the data were small numbers**, such as a current in microamperes or the curve of a diode; `least_squares` also missed fits with badly scaled parameters. Both now use the trust-region method of MINPACK. Of 192 test fits they find the minimum in 171, SciPy in 170; it was 137 and 153. `circuit_fit` uses the same solver.
- **A model that gives `nan` at the starting values is an error.** The starting values came back, from `least_squares` even as `converged = true`.
- **A slice with a fractional step ended the program.** `x[0:0.5:3]` ran until the memory was full, and `x[0:1.5:3]` took a step of 1. `zeros(1e12)` ended it, too, and so did other sizes beyond the memory, in `hann`, `linspace`, `eye`, `fft` or a product of matrices. All of these are errors that a script can catch.
- **`append` in a loop keeps a function of your own named `append`.** The fast path used the one that is built in.
- **Nothing leads out of `--sandbox` any more.** `StreamURL` was missing in the list of refused functions: a script in the sandbox could read a file and send it to a web address. Every connection is now also refused at the place where it is made. Paths of another computer (`\\server\share`) are not opened in the sandbox, because the name alone can carry data out. A script could end it with `sandbox_mode(false)`, and `spawn`, `pmap`, `parallel for`, `run ... on` and worker timers did not know of it: a function in them could write files and start programs. `animate`, `explore`, `algorigram`, `diagram_pipeline` and `flush` wrote their file in the sandbox. **`--dry-run`** had the same gaps, and a script started with `run_script` really wrote its files. If you use `--sandbox` for scripts of other people, update.
- **`axis=`, `dim=` and `seed=` arrive in every form of call.** `M |> sum(axis=1)` and calls through a module ignored them, a function of your own with a parameter `axis` got 0 for `axis="rows"`, and `table(dim=[1, 2])` lost the column.
- **A wrong `axis=` or `seed=` is an error.** `sum(M, axis=-1)` and `axis="rows"` summed down the columns, `seed="abc"` was seed 0.
- **`@x.sort(descending=true)`** sorts downwards. It ignored the option.
- **`find(X * w > 0)` works.** A mask of one column or one row was refused.
- **The handbook shows every option of `rfe`, `cv_stability`, `ablation_study`, `astar_mrmr`, `k_fold`, `compile`, `tree_model` and `svm_model`**, the digits of `round(x, 2)`, the base of `log(8, 2)` and `hop=` of `stft`. They worked, but were not described.
- **Ctrl+C at the `qu` prompt stops the running code** at its next statement and keeps the variables. It ended the prompt and lost the session.
- **`:vars`** lists only your variables, and `NO_COLOR` turns the colours of the prompt off.
- **Functions that share a line in the handbook show their own call form** in `help`, the editor and the prompt. `ylim(` showed `xlim(lo, hi)`, and 100 others were like it. The handbook also had wrong defaults for `adagrad`, `nadam`, `adamax`, `adabelief` and others.
- **"Fix with AI" could delete most of a long script.** Only the last 2000 characters were sent, but the answer replaced the whole file when it was applied. The whole file is sent now, and only the lines that change come back.
- **"Fix with AI" is offered only while the script that failed is open.** With another file in front it sent that file, with an error that was not in it.
- **Studio showed "Asking the model" for ever when an AI request had failed.** It shows the reason now.
- **A snippet could go into a script twice in Qu Studio**, when you came back to the editor from another view, or into another script when a picture was open. It goes in once, at the cursor of the open script, and all its lines get the indentation of that place.
- **The command palette starts empty.** It kept the last search, so the next one found nothing.
- **`base64_decode` refuses `=` in the middle of its input.** It was read as a zero.
- **`svd`, `pinv`, `cond` and least squares keep every digit.** For some well-conditioned matrices, up to half the digits were lost: an error of 3e-10 for a 480 x 44 matrix with condition number 47, now 1e-14. Complex matrices, `nnls` and the curve fits used the same step.
- **`svd` and `pinv` of a complex matrix with NaN are an error.** They never returned.
- **`x = request.by` ends at the end of its line.** After a dot, `by`, `to`, `in`, `step` and the other joining words are the name of a field; the next line was taken as part of the expression.
- **`exec(..., timeout=)` returns a long output.** With more than 64 KB, the program was stopped at the time limit and the output was empty. What a program printed before it was stopped is returned, too.
- **`shell` and `exec(shell=true)` pass quotes on under Windows.** `echo "a b"` arrived as `\"a b\"`, and `> "my file.txt"` failed.
- **`exec(program, [])` works.** The empty list was refused.
- **`read_input` in Studio, Jupyter and other kernels is an error that says what to do.** It hung for ever.

### Qu Studio: run, figures, output and export

- **Running a file starts with no figures.** Figures of earlier runs are no longer drawn over, and names opened by an earlier `import` are forgotten. Cells, selections and prompt lines still add to what is there. **Keep** now works: the earlier figures stay beside the new ones. A file with a typing error leaves everything as it was. The number in the `plot:` line is the figure's number, not the count of plot calls.
- **An edited module file is read again.** After a change in `helper.qu`, running the script that imports it still used the old functions until a restart.
- **Export writes the figures on screen.** PDF, HTML, LaTeX and `.qufig` no longer run the script again. PNG is in the list. The terminal names each file written.
- **Long output arrives whole.** Lines in the middle of long output were lost. The terminal says when earlier lines are not shown and offers "Save full output of the last run". Blank lines are kept.
- **Run during a run is refused.** Ctrl+Enter while a script was running started a second interpreter without the variables. Pressing Stop twice no longer reports an error.
- The prompt shows results, as `qu repl` does. `help(sin)` is the same as `help("sin")`.
- An error shows every call with its function, file and line. The file is the one that defines the function, also when another file or the prompt calls it. An error in a selection names the line in the file.
- A report written by a run is listed in the Figures panel with Open and Print. Printing one no longer changes the layout of the window afterwards. A short one no longer ends with an empty sheet.
- With one session per file, a running script keeps printing, and Stop still stops it, after another tab is chosen. Saving an untitled script keeps its variables and figures. Refresh in the right-click menu ends a running script and the interpreters of the tabs; the shared one keeps its variables.
- DSP Spectrum shows what the script prints. Changing the figure look says to press Run.

## [0.4.51]

### Added

- **A list of strings can be compared with a string** and gives a mask, so `filter(T, T.site == "A")` picks rows by a text column. All six comparisons work. It was an error ("expected a number, found list").
- **`value_counts(x)`** returns a table of values and how often each occurs, with `sort=`, `normalize=` and `missing=`.
- **`unique` takes a list of strings.** It was an error.
- **`filter(table, mask)` takes a list of true/false**, which is what `map` returns. It was refused.
- **`T.col = values` writes a table column**: it replaces a column in place or adds one, takes one value for every row, and has `+=` and the other forms. It was an error. `T["col"] = v` stays an error and says what to write.
- **`insert_column(..., replace=true)`** replaces an existing column.
- **`d[key] = value` writes one entry of a dict or record**, with `+=` and the others, and `r.field = value` writes a record field. It was an error; you had to write `d = set(d, key, value)`.
- **Whole-number powers of quantities.** `(3 m)^2` is `9 m^2` and `v.^2 / (50 Ohm)` is in watts. `**`, `.^` and `^=` work the same. Any power of a quantity was an error.

### Changed

- **A unit literal directly before a power is refused.** Write `(3 m)^2` for 9 m^2, or `3 * (1 m)^2` for 3 m^2. It was an error for every unit except bare `m` meaning milli, where `3 m^2` gave `0.000009`.
- **`hypot` keeps the unit.** `hypot(3 V, 4 V)` is `5 V`; it was `5`. `hypot(3 V, 4 A)` and `hypot(3 V, 4)` are errors; they were `5`.
- **A missing `end` names its block**, at the line that opened it. It was "expected `end`" at the end of the file. A wrong one, such as `end for` inside an open `if`, names both. An error in an imported file names that file; it named the importing script.
- **`range(3)` says what to write** (`range(0, 2)`), and `range(5, 1)` suggests a negative step. Both only said the step points away from the stop.

### Fixed

- **Qu Studio: each tab has its own undo history.** Ctrl+Z could put another file's text into the tab, and Save then wrote it to disk.
- **Qu Studio: closing the window asks about unsaved tabs** (Save all, Discard or Cancel), and closing a changed tab now offers Save. It dropped them without asking.
- **Qu Studio: the recovery copy covers every unsaved tab** and stays until you answer the restore question. It held one tab and was deleted while the question was still open. Each window has its own copy, so a second window no longer offers or deletes the work of the first. A file too large for a copy (about 5 MB in all) is named.
- **Qu Studio: Ctrl+R asks before replacing unsaved edits,** and Ctrl+Z undoes a reload.
- **Qu Studio: scripts typed in SeriPlot, Interactive and the GUI designer are kept** when you switch panels. SeriPlot and Interactive have "Open in editor".
- **Qu Studio: a catalog demo opens as a copy.** Save asks where to put it, and its files go to your open folder or Documents, not the installation. The two demos that failed on `savefig` run.
- **Qu Studio: a newly saved file appears in the file tree,** which also updates when you come back to the window.
- **Qu Studio: typing on after a save no longer warns "Changed on disk".** It took your own save for a change by another program.
- **Qu Studio: text typed with every tab closed starts a new tab.** It could not be saved.
- **The `as V` error points to `x in V`.** It said unit conversion was not implemented.
- **`describe` leaves NaN out.** It counted NaN as a value, printed NaN for the mean and gave quartiles that disagreed with `median`.
- **`insert_column` takes one value for every row**, as its documentation said. A number or a string was refused.
- **The documentation no longer says `1` and `"1"` are different dict keys.** They are one key, and one overwrites the other.
- **Zero and negative values no longer stretch a log axis to 1e-300.** The points are left out and a line says how many. `semilogx(y)` and `loglog(y)` number the samples from 1. `bode` refuses typed frequencies at or below zero and leaves out a model's DC point.
- **`"{}"` and JSON text such as `'{"k": 1}'` stay as written.** `"{}"` was a parse error at line 1, and the JSON text printed as `k` with no warning. `'{"id":42}'` printed `id` padded to 42 columns; to pad a text, give the direction: `'{"id":<42}'`. An error inside braces now quotes the piece.
- **`bar` takes a list of names**, as its help said: `bar(["a","b"], [1,3])`. It was an error.
- **`interp1` takes `method=`**, as its help said. It was an unknown keyword.
- **`stem`, `stair` and the bar plots refuse a marker string they cannot draw.** It was dropped. `stem` uses `ms=`; it ignored it.
- **`errorbar(marker=...)` draws the marker instead of the centre dot.** It drew both.
- **`print` inside a spawned function is shown** by the `join` that collects the worker. It was discarded.
- **`serve`: the 503 "too many connections" reply arrives whole.** On Windows a client could see it cut off.
- **`semilogy` after `yyaxis right` changes the right axis only**, and `semilogx` after `xxaxis top` the top axis only. They made the left and bottom axis logarithmic too.
- **A logarithmic top axis (`xxaxis top`, `xscale("log")`) is labelled with the values.** It was labelled with their logarithms, 0 to 2 for 1 to 100.
- **`zoom_inset` from zero on a log axis starts where the axis does.** It squeezed all points into one spot.
- **`errorbar` keeps a point whose error is NaN inside the axes.** It could lie outside them.

## [0.4.50]

### Changed

- **`xticks` on a log axis takes data values, with labels too.** `xticks([0.001, 0.01, 0.1])` plus `xticklabels(...)` read the positions as exponents and put the labels at the wrong places, without a warning. A script that passed exponents (`xticks([-3, -2, -1])`) to get around this must now pass the values. The same applies to `yticks` on a log right-hand axis.
- **An unknown marker is an error** that lists the valid ones. `plot(x, y, "banana")` drew a line.
- **`semilogx`, `semilogy` and `loglog` take every option `plot` takes**, such as `ms=`, `fill=`, `lw=` and `alpha=`.

### Added

- **Marker `"."`**: a small filled dot. It used to draw a line.
- **The line style may come first**, as in MATLAB: `"-o"` is `"o-"`.
- **Markers `"_"` and `"|"`**: a level and an upright stroke. They used to draw a line, or nothing at all with `lw = 0`.

### Fixed

- **`xticks` without `xticklabels` works.** It had no effect on any x axis.
- **Ticks set outside the axis range are left out** instead of being drawn beside the plot.
- **Tick labels show the numbers you gave.** `xticks([1.5, 2.5, 3.5])` and `yticks([1.25, 1.5])` were labelled `2, 2, 4` and `1.2, 1.5`; a colorbar's `ticks=` too. A tick outside the axis no longer changes how the others are written.
- **`zoom_inset` repeats every marker and joined line** (`"d"`, `"^"`, `"o-"`, ...). It used to leave most of them out.
- **Missing points no longer damage PDF files.** A `NaN` or infinite value in a marker plot was written into the PDF as the word `NaN`, which is not valid PDF.
- **The `fontsize` documentation named the wrong unit.** A bare number is in canvas units (0.1 mm), not points; `fontsize(pt(10))` gives points. The behaviour is unchanged.
- **`serve`: a refused request now gets its whole error reply.** When a request was turned away before it had been read in full (headers too large, body over 1 MB), the server closed the connection over the unread bytes; on Windows a client could then see the reply cut off or not at all.

## [0.4.49]

### Added

- **Qu Studio: the AI assistant is optional and off by default.** A new master switch (`Enable AI assistant (off by default)`, in the AI settings; palette: `AI: Turn on` / `AI: Turn off`) gates every AI feature. While it is off Studio shows no mascot chat, no "Fix with AI", no AI Assist bar, no AI palette entries and no Ctrl+Alt+Space completion, and the backend refuses every AI command (`llm_chat`, `llm_complete`, `llm_fix_error`, `llm_transform_code`, `test_llm_provider`, `list_llm_models`) with `AI is off - turn it on in Settings` before it builds a request, reads a key, loads a model or opens a connection. When on, a status-bar chip (`AI: Anthropic -> api.anthropic.com`, `AI: Local`) shows where requests go, and clicking it turns AI off at once, discarding any reply still in flight. A settings file from an earlier version loads as off. What each provider receives is documented in the Studio chapter ("AI assistant"), together with what is not delivered yet.

### Changed

- **`--sandbox` refuses `llm_load`.** Loading model weights (a bundled name, which may download them, or any local path) is now on the sandbox deny list, in every build.

## [0.4.48]

### Changed

- **Chained comparisons**: `0 <= x < 5` is now `0 <= x and x < 5`, with `x` evaluated once, as in Python. Before, `<` `<=` `>` `>=` folded to the left, so `0 <= x < 5` compared the true/false of `0 <= x` with 5 and was `true` for every `x` (`0 <= 7 < 5` printed `true`; on a vector `0 <= [-1, 2, 4, 9] < 5` gave `[T, T, T, T]`). All six comparisons (`< <= > >= == !=`) now share one precedence level and chain in any mix (`a == b == c`, `a < b > c`). Single values short-circuit once a link is false; vectors give the elementwise AND of the links, equal to `(0 <= x) & (x < 5)`; a length mismatch is the usual comparison error; units follow the single-comparison rules link by link. A parenthesised comparison is an operand, so `(0 <= x) < 5` keeps its old meaning. Behaviour change to know about: `a < b == c` used to mean `(a < b) == c` and `a == b < c` used to mean `a == (b < c)`; both are now chains, so write the parentheses if the old reading was meant. Works in `if`/`while`/ternary, `assert`, comprehension filters and `on every` (which reads all variables of the chain). (*Changed in v0.4.48*)
- **Units on single values**: `sin`, `cos`, `tan`, `sec`, `csc`, `cot`, the inverse and hyperbolic trig functions, `exp`, `exp2`, `expm1`, `log`, `ln`, `log2`, `log10`, `log1p`, `gamma`, `lgamma`, `erf` and `erfc` given a quantity with a physical unit (or a temperature) are now an error that names the function, the value and the fix (`sin needs a dimensionless or angle value, got 1 V; divide by a reference, e.g. x / (1 V)`); before, `sin(1 V)` quietly returned `sin(1)`. Angles are plain numbers and still work (`sin(30 deg)` is `0.5`); quantities that cancel (`2*pi*(50 Hz)*(0.01 s)`) are plain numbers and still work. Arrays in a unit give the same message. `atan2` needs both arguments in the same unit. `sqrt` of a quantity keeps the unit when the result has one (`sqrt((2 V) * (2 V))` is `2 V`; before it was `2`); a half-power result (`sqrt(4 V)`) still returns the plain number, because the dimension system holds whole exponents only. A vector literal that mixes a quantity with a bare number (`[1 V, 2]`, `[0, 1 V]`, `[1 V, true]`) is now an error instead of `[1, 2] V`, as `1 V + 2` already was. (*Changed in v0.4.48*)

Single-quantity gaps found while probing and deliberately NOT changed: `round(1.5 V)` is `2` (unit dropped; `floor`/`ceil` also return bare numbers), `hypot(3 V, 4 V)` is `5`, `cbrt(8 V)` is `2`, `sign(-2 V)` is `-1`, `sqrt(4 V in mV)` is `63.2455` (the odd-dimension plain-number fallback reads the stored 4000, not the SI value), `sqrt(-4 V*1 V)` prints `NaN mV`, `x = []` then `x = append(x, 1 V)` gives the plain `[1]` while `append([], 1 V)` gives `[1] V`, `sqrt` of an array in a unit is an error, `(2 V) ^ 2` is an error ("`^` is not defined between a V quantity and a plain number") so squares are written `(2 V) * (2 V)`.

## [0.4.47]

### Added

- **`serve(port)`**: serves the current folder over HTTP like `python -m http.server` (GET/HEAD, `index.html` for a folder, content types, 404, no directory listing, nothing outside the folder). `serve(8080, "site/")` serves another folder; `serve(8080, api=handler)` sends `/api/...` requests to a Qu function of one argument `req` (`method`, `path`, `query`, `headers`, `body`) and replies with whatever it returns as plain JSON, 500 with a JSON error if it raises. Binds 127.0.0.1 unless `open=true`; 1 MB body cap, read timeouts; denied by `--sandbox`; `max_requests=n` makes it return. Documented with a "Not delivered" list (TLS, WebSockets, listings, ...).
- **`to_json(value)`**: plain JSON text (records to objects, tables to arrays of row objects, NaN/Inf to `null`); `jsonify` still writes Qu's own save envelope.

## [0.4.46]

### Added

- **Backtick-escaped names**: `` `end` `` is always a plain identifier, so a reserved word can be a name, in every position a name stands: assignment targets (`` `end` = 1 ``, `` `after`[2] = 5 ``, `` `end` += 1 ``), reads, function names and parameters, `for` variables, record fields (`` r.`end` ``, `` {`end` = 1} ``), table columns, keyword arguments and `` on change(`on`) ``. An escaped soft word (`` `on` ``, `` `after` ``, `` `print` ``) opens no block or command. The content must be a plain identifier; `` `a b` ``, an empty pair of backticks and an unterminated backtick are parse errors that say so, and `` `x` `` is just `x`. A bare keyword used as a name now says "`end` is a keyword; write `` `end` `` to use it as a name". `qu fmt` leaves the backticks as written. (*Added in v0.4.46*)
- **`assert`, `assert_close`, `assert_equal`**: `assert <condition> [, <message>]` (also `assert(cond, message)`) does nothing when the condition is `true` and otherwise raises a catchable error of type `AssertionError` reading `assertion failed: x >= 3 -- x must be at least 3`, with the line number; uncaught, it ends the script with exit code 1. The condition must be `true` or `false`: a number or text is an error, and a vector comparison is an error pointing at `all(...)` / `any(...)`. `assert` stays an ordinary variable name where no condition could follow (`assert = 3`, `assert[1]`). `assert_close(a, b, rtol=1e-9, atol=0, equal_nan=false, message=)` compares numbers, vectors, matrices, complex values and values with units (same unit required) and reports the first bad element, how many are bad, the largest absolute and relative errors and the tolerances; a shape mismatch is an error naming both shapes, and NaN never equals NaN unless `equal_nan=true`. `assert_equal(a, b, message=)` compares any two values exactly and says where they first differ (vector index, list index, record field, table column and row, string character). The rest of spec §59 (`test`/`bench`/`testbench` blocks, property tests, `assert_shape` and the other assertion families) is marked in the spec and grammar as planned, not implemented. (*Added in v0.4.46*)

## [0.4.45]

### Added

- **`on every`**: the member of the `on` family that fires on every write, not only on a flip or a different value. `on every <condition> [do] ... end` runs after each assignment to anything the condition reads, for as long as the condition is true (`x = 5; on every x < 3 do ... end; x = 2; x = 1; x = 0` runs three times); `on every(x) [do] [v] ... end` runs on every write to a variable, field or element, the same value included, `v` being the new value. Both take `once`, `repeat=n`, `as h` / `name=h`, `reentry=`, `now=` and `pause`/`start`/`remove`/`rearm`/`handler_stats` on the handle; the handle prints as `handler(on every x < 3, enabled)`. A bare variable called `every` in a condition (`on every == 1`, `on every do`, `on every once`) still parses as before. A condition that calls a user function, or reads a handle, is refused because the writes it depends on cannot be told. (*Added in v0.4.45*)

## [0.4.44]

### Added

- **List comprehensions**: `[x * 2 for x in xs]` and `[f(x) for x in xs if x > 0]`. The iterable is read as a `for` loop reads it (ranges, vectors, lists, table rows); the variable does not leak or overwrite an outer one. All numbers give a vector, all booleans a mask, anything else a list. One `for` clause only; the brackets may span lines. (*Added in v0.4.44*)
- **`colnames(t)`** returns a table's column names as a list of strings, and **`keys(t)`** now accepts a table and returns the same. (*Added in v0.4.44*)

### Changed

- **`read_npz` / `read_npy` read string arrays** (`<U5`, `|S3`): numeric members load as before and a string member becomes a list of strings, instead of the whole file being refused. Strings in two or more dimensions are still an error. (*Changed in v0.4.44*)
- **`after`, `every` and `at` as variable names**: `after[i] = v`, `after[0] + 1` and `after.x` no longer parse as a timer with a missing duration; `after .5 do ... end` is unchanged. `qu fmt` and the REPL's block detection share the rule. (*Changed in v0.4.44*)

### Verified, not changed

- `welch(...)` already returned a spectrum with `.freq` (Hz, one per bin), `.df`, `.bins` and `.N` since v0.2.4; a test now pins it.

## [0.4.43]

### Added

- **`on frame(port, layout, ...) do f ... end on`** calls a handler for each frame whose check passed, while `run_for` or `wait until` waits. Damaged frames are counted (`frame_stats`) and never delivered; the run prints the counts. A half-received frame is thrown away and counted after `timeout=` (default 1 s). (*Added in v0.4.43*)
- **`on timeout(port, seconds) do q ... end on`** fires when a port has been quiet that long, and again only after new data. (*Added in v0.4.43*)
- **`every 0.1, worker=true as h do ... end`** runs each firing on its own worker; a firing that finds the previous one still running is skipped and counted, never queued. `handler_stats(h)` reports `fired` and `skipped`. (*Added in v0.4.43*)
- **`cancel(h)`** and **`cancelled(h)`** stop a `spawn`ed worker or a handler cooperatively; `finally` always runs, no `catch` stops it. (*Added in v0.4.43*)
- **`wait until cond, timeout=seconds`** waits while serving timers and handlers, and raises a `TimeoutError` at the limit. (*Added in v0.4.43*)

### Changed

- `wait until cond` followed by statements is the polling loop only with `do` or a closing `end until`; otherwise it is the new bodiless wait. (*Changed in v0.4.43*)
- A `run_for` with an event source or a worker timer follows the wall clock. (*Changed in v0.4.43*)

Tried on virtual ports and a local TCP connection only; no real serial instrument.

## [0.4.42]

### Added

- **`scpi(port, command)`** asks an instrument on a serial port or TCP connection and returns the reply: `idn = scpi(port, "*IDN?")`. `reply="number"`, `"int"`, `"numbers"`, `"bool"` or your own function parses it; `timeout=`, `terminator=`, `reply_terminator=`, `retries=` and `max_len=` for the rest. A missing, cut-short or unparsable reply is an error, as are SCPI's overrange codes; a late reply to a timed-out query is waited out and reported. (*Added in v0.4.42*)
- **`plot(..., decimate=n)`** (also `stair`, `semilogx`, `semilogy`, `loglog`) draws about `n` points of a long line and keeps the minimum and maximum of every run, so a spike stays visible. Off by default. (*Added in v0.4.42*)
- **`update_plot([x,] y)`** puts new data into a line on the current axes without making a new figure, for plots that follow an acquisition. (*Added in v0.4.42*)
- **`savefig("live.html", refresh=seconds)`** writes a page that reloads itself in any browser and shows the age of what it shows. (*Added in v0.4.42*)
- **Paced virtual ports**: `serial_pair` and `serial_mock` take `rate=` (bytes per second) or `baud=`, and `latency=`, to test acquisition code in real time without hardware. (*Added in v0.4.42*)
- **`on error e ... end on`** runs when an error that nothing caught is about to stop the script, to log it or close ports. It cannot resume, and the script still fails. (*Added in v0.4.42*)
- `e.type` is `"TimeoutError"`, `"ReplyError"` or `"FrameError"` for those failures; `qu run` warns about a failed worker that was never joined. (*Added in v0.4.42*)

### Fixed

- `catch` and `unsafe` stopped `exit()`, so the lines after them ran. `exit()` now passes through both; `finally` still runs. (*Fixed in v0.4.42*)

### Changed

- `savefig` to `.html` now replaces the file whole, so a browser never reads half a page. (*Changed in v0.4.42*)

Tried on virtual ports and a local TCP connection only; no real serial instrument.

## [0.4.41]

### Changed

- `read_csv` and `parse_csv`: an empty cell, `NA`, `N/A` or `#N/A` in a
  column of numbers now reads as `nan` (v0.4.41). The column stays numeric
  instead of becoming a list of strings. A script that looked for `""` or
  `"NA"` in such a column needs `isnan` instead.

### Fixed

- **`for step = 1 to 3` now says that `step` is a keyword**, as do other places that expect a name; it said only "expected an identifier".
- **A training loop written with `param` and `grad` no longer keeps every step.** `W = param(W - lr * g)` held each step's tensors for the life of the program: 800 steps of a small layer peaked at 1.6 GB, and now peak at 17 MB. Gradients are unchanged. A tensor made before `tape_reset()` now differentiates correctly; it could give a wrong gradient or crash the interpreter.
- **A `for` loop no longer costs the length of the arrays it indexes on every entry.** An inner `for` reading or writing `b[k]`, nested in another loop, copied the whole of `b` twice each time it started; with 200 000 elements that was 17 s against 0.1 s for the same work with `while`. `for x in b ... break` no longer copies `b` either.
- **Fast-path loops now behave like every other loop.** A simple `for` or `while` body could give different results from the same body run by the interpreter:
  - `ref`-shared variables were treated as separate inside the loop, so writes through one were lost;
  - a function that only read a global in a loop kept a private copy of it, and did not see later changes;
  - a loop that ran zero times still assigned `0` to its loop variable and to names first assigned in its body;
  - a fractional index such as `b[0.5]` was truncated instead of refused.

## [0.4.40]

Fixes from the formal design review of 0.4.38. Several of them turn an answer
that was silently wrong into an error, so a script that relied on one now
stops and says why.

### Added

- **`vmap` takes several arguments and `axes=`**: `vmap(f, X, w, axes=[0, none])` maps over the rows of `X` and passes `w` whole to every call. Without `axes=` all arguments are mapped and must have the same length. Before, extra arguments were not passed to `f`. (*Added in v0.4.40*)

### Changed

- **`not` binds looser than the comparisons.** `not x == 5` is now `not (x == 5)`; it was `(not x) == 5`, so the "is not 5" branch was skipped for `x = 3`. `not` is still tighter than `and`/`or`, and `~` still binds like unary minus. (*Fixed in v0.4.40*)
- **A vector of numbers is not a condition.** `if [0, 0]` took the branch and `while x` never ended; `if`, `while`, `until` and `c ? a : b` now ask for `any(...)` or `all(...)` when the vector has more than one element. Masks still ask "is any element true". (*Fixed in v0.4.40*)
- **`const` is read-only.** Assigning a constant (also `+=`, an indexed write, a `for` variable or a `ref` to it) is an error naming the declaration line, and `const N as integer = 2.5` is refused instead of dropping the contract. (*Fixed in v0.4.40*)
- **NaN propagates through `max`, `min`, `median`, `quantile`, `percentile`, `iqr`, `argmax` and `argmin`**, as the documented default `on_invalid="propagate"` says; `argmax`/`argmin` give the index of the first NaN. Use `on_invalid="ignore"` for the old skipping. Two-argument `max(a, b)` is unchanged. (*Fixed in v0.4.40*)

### Fixed

- `s[true]` and `s[false]` read elements 1 and 0; a single boolean is now an error that shows how to write a mask. (*Fixed in v0.4.40*)
- `sort(x, "desc")`, `sort(x, "descending")` and `sort(x, 1)` sorted ascending without a word. `sort`, `argsort` and `sort_by` now take `true`/`false`, `"desc"`/`"descending"`, `"asc"`/`"ascending"` or `descending=`, and refuse anything else. (*Fixed in v0.4.40*)
- `head`, `tail`, `first`, `last`, `flip`, `range`, `fft` and `ifft` ignored or guessed at an argument of the wrong type (`head(v, "zzz")` gave five elements); they now refuse it. (*Fixed in v0.4.40*)
- A variable called `timer`, `table` or `signals` was bypassed by the `timer.start()` alias: `timer = timer(); timer.start()` started the global stopwatch instead. The alias now applies only when no such variable exists. (*Fixed in v0.4.40*)
- `tools/check_docs.sh` stopped before checking anything: the example extractor crashed on a fence written inline. It now reads fences only at the start of a line. (*Fixed in v0.4.40*)

### CI

- The integration tests of `qu-interp` and the lexer and parser tests now run in CI (advisory on Linux until seen green there). (*Fixed in v0.4.40*)

## [0.4.39]

### Added

- **Named arguments for functions you define**: `f(1, b = 5)` and `f(b = 5, a = 1)` now work on functions written with `function` or `:=`, on lambdas, and on function values (`g = f; g(1, b = 5)`). A name the function does not have is an error that lists its parameters and suggests the nearest, a parameter given both ways or left out is an error, and a parameter skipped in the middle keeps its default only when that default is a constant. A function with several definitions cannot be called by name. Spec section 44.5. (*Added in v0.4.39*)
- **`windows(x, size, hop=, tail=)`**: the overlapping frames of a signal as a list to loop over (`for frame in windows(x, 1024, hop = 256)`). The end of the signal is stated, not guessed: `tail` is `"drop"`, `"pad"`, `"keep"` or `"error"`, and a frame longer than the signal is an error. (*Added in v0.4.39*)
- **`grad(f, x)` and `grad(f)` for plain functions**: the gradient of a scalar function at a point, or the gradient function itself (`g = grad(f)`; `g(2)`). A vector-valued function points you to `jacobian`. The tracked-loss form `grad(loss, wrt=X)` is unchanged. (*Added in v0.4.39*)

### Fixed

- A named argument given to a function stored in a variable (`g = (a, b = 5) := a + b; g(1, b = 2)`) was dropped without any error, so the default (`b = 5`) was used silently. It is now bound by name, or refused. (*Fixed in v0.4.39*)
- **A unit in a plain index is an error, not a position.** `x[50Hz]` on an ordinary vector used to drop the unit and read element 50 without a word; it now says what is wrong and how to fix it. Signals and spectra still take units (`s[0.5s]`). (*Fixed in v0.4.39*)

### Changed

- **Simulation player** (`sim_export_html`, the cart-pendulum demo and every `sim` page): playback follows the clock in linear simulation time, with no easing of the speed, so pause is immediate and the dynamics are not bent; a long frame advances by the time that elapsed (up to 0.25 s); a hidden tab pauses and resumes re-anchored instead of jumping. New: single-sample step buttons (`,` and `.` keys), a Trail switch, an in-page Reduce motion switch, a shorter and fainter tip trail, faint shading beyond force limits, and marks where a limited signal sits on its limit. (*Changed in v0.4.39*)

## [0.4.38]

Silent-wrong-answer sweep: input that should error, or keep its unit and time origin, used to return a plausible wrong value.

### Fixed

- **A failed `x += ...` no longer corrupts `x`.** The in-place update took the value out of its variable first; when the operation then failed (`x += (1, 2)`, `v += [1, 2]` on different lengths), a `try` that caught the error went on with `x` set to `false`. The variable now keeps its value. `x += "a"` on a number is the same as `x = x + "a"` (text `5a`). (*Fixed in v0.4.38*)
- **Format specs are honoured.** `{x:.1%}` printed the number unformatted; `{y:8.3f}` printed two decimals instead of three and ignored the width; `+`, fill, alignment and zero padding were ignored. A spec is now `[[fill]align][sign][0][width][,][.precision][type]` with types `f e E g d % x X o b sci tex s`, and a spec that is none of these is an error listing the supported forms. `{x:.3}` (precision, no type) is unchanged. (*Fixed in v0.4.38*)
- **`bitand`, `bitor`, `bitxor`, `bitcmp` refuse numbers past 2^53**, as the operators `|`, `&`, `xor` already did, instead of answering from bits the number had already lost (`bitor(2^53, 1)` was `2^53`). (*Fixed in v0.4.38*)
- **`append([], true)` is a mask** (`[T]`), like `[true]`, instead of the number vector `[1]`; `h = []` then `h = append(h, flag)` collects flags. (*Fixed in v0.4.38*)
- **Printing a signal shows its unit and start time**: `signal(Fs=10, unit=V, t0=5) [...]`. A signal with neither prints as before. (*Fixed in v0.4.38*)
- **`medfilt`, `smooth`, `savgol`, `detrend` and `conv(..., mode="same")` keep a signal a signal**, with its rate, start time, unit and markers, instead of returning a bare vector (`detrend` and `conv` drop the calibration, which no longer describes the samples). `conv` with `mode="full"`/`"valid"` still returns a plain vector. (*Fixed in v0.4.38*)

## [0.4.37]

### Added

- **`wait_any(sources, timeout=)`** waits for the first of several channels and byte sources (serial ports, TCP connections, streams, processes) and returns `{index, ready, timed_out, value}`; a timeout is a record with `timed_out = true`, never data. (*Added in v0.4.39*)
- **`read_line(port, timeout=seconds)`** and the other readers take a per-call `timeout=` on a serial port; a line cut short by the deadline is not returned. **`serial_flush(port)`** drops late input and returns how many bytes it dropped. (*Added in v0.4.39*)
- **Bounded channels**: `channel(cap=n, on_full="block"|"drop_oldest"|"drop_newest"|"error")`, `channel_send(ch, v, timeout=)` and `channel_dropped(ch)`. A plain `channel()` is unchanged. (*Added in v0.4.39*)
- **`read_frame(src, layout, sync=, count=, crc=, ...)`**, **`frame_stats(src)`** and **`crc_value(bytes, kind)`**: a check-verified frame reader that resynchronises after corruption (kinds `crc8`, `crc16-ccitt`, `crc16-xmodem`, `crc16-modbus`, `crc32`, or your own function), with counts of bad frames and skipped bytes. Example: `example_codes/serial/framed_acquisition.qu`. (*Added in v0.4.39*)
- **`ring(n, on_full=)`**, **`push_all(r, values)`**, **`read(r, [n])`** and **`ring_overflow(r)`**: a fixed buffer of the newest samples with an overflow counter (a `fifo` with accounting; `fifo` gains `ring_overflow` too). (*Added in v0.4.39*)

### Changed

- The error for `timeout=` on a reader that is not a serial port now says the keyword is for serial ports; the old message said the timeout could only be set when the port is opened.

## [0.4.36]

### Added

- **Qwen-style layers**: `qwen_layer` (RMSNorm, grouped-query attention with rotary position embeddings and QKV biases, SwiGLU feed-forward, causal) and `rmsnorm_layer` for `sequential`; gradients are checked against finite differences. Example: `example_codes/deep_learning/char_qwen.qu`. (*Added in v0.4.36*)

## [0.4.35]

### Added

- **Explaining models**: `shap_values` (exact or sampled Shapley values for any model), `lime_explain`, `partial_dependence`, `plot_shap` and `plot_lime`. Example: `example_codes/deep_learning/explain_model.qu`. (*Added in v0.4.35*)
- **Feature selection**: `mrmr` (greedy), `mutual_info_regression`, and `astar_mrmr(..., kind="regression")`, which used to be refused. (*Added in v0.4.35*)

## [0.4.34]

New optimizers, an Optuna-style tuner, and scoring and plotting helpers for models.

### Added

- **Scoring and plotting**: `score_classifier`, `score_regressor`, `plot_confusion`, `plot_roc`, `plot_pr`, `plot_pred_vs_true`, `plot_residuals`, `plot_compare`, `plot_history`, `plot_rewards`, `plot_tune`; `auc(x, y)`; `average=` for `f1`/`precision`/`recall`; `fit(verbose="bar")` progress bar with ETA. Example: `example_codes/deep_learning/evaluate_and_plot.qu`. (*Added in v0.4.34*)
- **Newer optimizers** `lion`, `radam`, `adabelief`, `lamb`, `ademamix` and `muon` for `fit(optimizer=...)` and the RL agents, and **`make_optimizer(name, ...)`** to pick any optimizer by name. (*Added in v0.4.34*)
- **Hyperparameter search**: `tune(objective, space, trials)` with a TPE sampler (as in Optuna), ranges `float_range`, `int_range`, `one_of`, `search_space`, early stopping and a rough parameter importance. Example: `example_codes/deep_learning/tune_network.qu`. (*Added in v0.4.34*)

## [0.4.33]

Serial and acquisition groundwork: a frame parser that no longer slows down as its buffer grows, a timeout for `channel_recv`, and error messages that say what Qu does instead.

### Added

- **`channel_recv(ch, timeout=seconds)`** waits at most that long and returns `none` if nothing arrived. (*Added in v0.4.33*)
- **Serial cookbook** in the concurrency chapter: request with retry, a resynchronising frame reader, one worker per instrument, waiting on several sources. All examples run on virtual ports; none was run against real hardware. The chapter now says a serial handle can be passed to `spawn`ed workers (verified on `serial_pair`). (*Added in v0.4.33*)

### Changed

- `unpack(buf, spec, at=k)` copies and checks only the bytes it decodes, so a call costs the same on a 1 MB buffer as on a 1 kB one. It used to check the whole buffer on every call (2.1 ms per call at 1 MB), which made a frame parser quadratic. (*Changed in v0.4.33*)
- Error messages that point to the Qu way: `async`/`await` (use `spawn`, channels, `on`), `%` as remainder (write `7 mod 3`), `mod(7, 3)` (write `7 mod 3`), a `timeout=` on `read_line` and the other readers (the timeout belongs to the port), and `s[1]` on a string (use `substr`, `mid`, `chars`). (*Changed in v0.4.33*)

### Changed (may break scripts)

- `channel_recv(ch, timeout_ms=...)` and any keyword other than `timeout=` is an error. They were ignored and the call waited forever. (*Changed in v0.4.33*)
- `read_line(p, timeout=...)` and the other readers: the message now says where the timeout lives; it was an error before too.
- `unpack` no longer reports a value that is not a whole number in 0..255 when it lies outside the bytes being decoded; it used to refuse the whole buffer. A bad byte inside the decoded bytes is still an error. (*Changed in v0.4.33*)

## [0.4.32]

One set of readers and writers for every byte source, virtual serial ports, and named layouts for `unpack`.

### Added

- **`byte_stream(b)`**: an in-memory stream over bytes or text, read and written like a file. (*Added in v0.4.32*)
- **`serial_pair()`** and **`serial_mock(fn)`**: virtual serial ports, so serial code runs with no hardware. `timeout_ms=`, `corrupt=` (flip one received bit), and `lines=false` for binary commands. (*Added in v0.4.32*)
- **`unpack(b, spec, at=offset)`**, and named layouts: `"{f: f32, re: f32}"` gives a record, `"21{f: f32, re: f32}"` a table. `pack` takes the same layouts. (*Added in v0.4.32*)
- **`read_int8`, `read_uint8`, `write_int8`, `write_uint8`.** (*Added in v0.4.32*)

### Changed

- All readers and writers work on files, streams, serial ports, TCP connections and process output (output is read only). Most took only a file: `read_float(port)` and `write_line(port, s)` were errors. (*v0.4.32*)
- A fixed-size read that does not get all its bytes returns `none` and consumes none of them. `read_struct`/`read_structs` used to consume the fields of a half record. (*Changed in v0.4.32*)

### Changed (may break scripts)

- `read_bytes` on a silent serial port returns `none`; it returned `[]`. (*Changed in v0.4.32*)
- `write(conn, data)` on a TCP connection sends the data; it printed to the console. (*Changed in v0.4.32*)
- `write(port, bytes)` rejects values outside 0-255; they were clamped. (*Changed in v0.4.32*)
- `write(f, v)` on a file opened `"wb"`/`"ab"` writes a vector as bytes; it wrote the printed text. (*Changed in v0.4.32*)
- In a string, a brace group that is a layout (`"{x: u8}"`) stays as text; it printed `x`. (*Changed in v0.4.32*)

## [0.4.31]

Arrays with units work, signal generators no longer invent missing arguments, and training gains file datasets, checkpoints and reinforcement learning.

### Fixed

- Units that cancel in a product give a plain number: `10 Hz * 2 s` was `20 dimensionless`, and `cos(2*pi*50 Hz*t)` with `t` in seconds failed. (*v0.4.31*)
- `print` and `str` of an array with a unit dropped the unit: `[1 V, 2 V]` showed as `[1, 2]`. (*v0.4.31*)
- Arrays with units can be indexed, sliced, assigned into, looped over, joined, compared, converted with `in`, and used in `+ - * /`. Most of these were errors. (*v0.4.31*)
- A value converted with `in` gave wrong arithmetic: `(5 V in mV) + 1 V` was `5001 mV`; it is `6 V`. (*v0.4.31*)
- `save_model` refuses a `sequential(..., input=)` model before creating the file. Not tested: it needs the `h5-models` build. (*v0.4.31*)

### Changed (may break scripts)

- **`sine`, `multisine`, `chirp`/`sweep`, `square`, `sawtooth`, `triangle`, `impulse`, `pwm`: a missing required argument is an error.** `sine(5, 100)` used to make a one-sample signal. (*Changed in v0.4.31*)
- A generator argument with the wrong unit is an error, and so is a negative `n`. (*Changed in v0.4.31*)
- A function that cannot keep an array's unit (`sin`, `sqrt`, `fft`, ...) is an error; it returned bare numbers. Divide by the unit first: `x / (1 V)`. (*Changed in v0.4.31*)
- Writing a quantity into an element of a plain array is an error; the unit was dropped. (*Changed in v0.4.31*)
- `min`, `max`, `append` with a mix of quantities and bare numbers is an error. (*Changed in v0.4.31*)

### Changed

- Convolution layers train faster: the MNIST example went from about 15 s to about 8 s per epoch. (*v0.4.31*)
- Convolution now runs on the matrix-multiply kernel and batch normalization was rewritten: one training batch of the cats-vs-dogs network went from about 205 ms to 65-85 ms in a layer-engine benchmark. (*v0.4.31*)

### Added

- `duration=` gives a generator's length as a time: `sine(50 Hz, 1 kHz, duration=20 ms)`. (*Added in v0.4.31*)
- **File-backed datasets** `idx_dataset`, `binary_dataset`, `image_folder_dataset` and `dataset_batch`: `net.fit(data)` decodes one batch at a time, with random flip/shift augmentation. (*Added in v0.4.31*)
- **Long training runs**: `.fit` takes `validation=`, `verbose=`, `patience=` (early stopping with the best weights), `checkpoint=`, `schedule="cosine"` and `warmup=`; plus `save_weights`, `load_weights` and `net_evaluate`. (*Added in v0.4.31*)
- **`dense_layer(units, per_step=true)`** for next-token models. (*Added in v0.4.31*)
- **Examples** in `example_codes/deep_learning/`: MNIST, cats vs dogs, and a character-level transformer.
- **Reinforcement learning on your own environments**: `rl_env(reset, step, actions=)` turns two Qu functions into an environment; `dqn`, `ppo` and `reinforce` train a network on it (or on `gridworld_env`), and `rl_evaluate` plays it. `q_learning` and `sarsa` accept an `rl_env` built with `states=`. Example: `example_codes/deep_learning/cartpole_rl.qu`. (*Added in v0.4.31*)

## [0.4.30]

Saving work, data files with checked appending, checkpoint and restore, and `pause()`. See the File I/O chapter, "Saving work, recording data, resuming".

### Added

- **`write_data(path, x)` / `read_data(path)`**: the ending picks `.csv`, `.json`, `.bin` or `.npy` (`.npz` and `.mat` read only). `append=true` adds to a file and refuses a different kind, shape, rate, unit, calibration or start time. (*Added in v0.4.30*)
- **`checkpoint(path)` / `restore(path)`**: variables, timer state and `on` handler state. No code is stored; `restore` names everything it could not restore, and `strict=true` makes that an error. (*Added in v0.4.30*)
- **`save(path)`** saves the whole workspace; **`save(path, s, M)`** takes variables by bare name, function locals included; **`append=true`** (with `replace=true`) adds to a file. (*Added in v0.4.30*)
- **`pause()`** waits for Enter and **`pause(2 s)`** waits that long. It never blocks when input is not a terminal. (*Added in v0.4.30*)

### Fixed

- `load` keeps the type fixed by `$`, `%`, `!`. (*v0.4.30*)
- `save` keeps units on vectors and matrices (it refused them), a table's row index, and complex numbers holding NaN or infinity (such a file could not be loaded). (*v0.4.30*)
- `save_all` no longer fails because one variable is a function; it names what it left out. (*v0.4.30*)
- A damaged save file with a matrix or complex array of the wrong length is an error, not a crash. (*v0.4.30*)
- `save`, `save_all`, `write_csv`, `write_npy` and `write_npz` replace the target only once the new content is fully written. (*v0.4.30*)
- `load` updates `ref` aliases of the variables it writes. (*v0.4.30*)
- The VS Code, Sublime, Vim and Notepad++ grammars no longer colour `restore` as a keyword; the language never had it. (*v0.4.30*)

### Changed (may break scripts)

- **`pause` alone on a line waits for Enter.** It did nothing. (*Changed in v0.4.30*)
- `save(path)` with no names wrote an empty file; it now saves the workspace. (*Changed in v0.4.30*)
- Inside a function, `save(path, "x")` is an error when a local `x` and a module `x` differ; it wrote the module one. (*Changed in v0.4.30*)

## [0.4.29]

Type suffixes on names.

### Added

- **Type suffixes**: `$` text, `%` whole number, `!` decimal number. `count% = 3.7` stores 4 and fixes the type of `count`; a later `count = 2.5` is an error, never rounded. `count` and `count%` are one variable. In an expression (`n = raw%`) only the value read is converted. Arrays and lists convert element by element; signals keep their rate and quantities their unit. Also on function parameters and `for` variables. See language spec 11.1. `to_int` and `to_float` are unchanged. (*Added in v0.4.29*)

### Changed (may break scripts)

- **A statement written `a!=b`, with no space after the name, is a parse error.** It compared and discarded the result; it would also have read as an assignment through the new `!` suffix. Inside expressions `a!=b` is unchanged, and `a != b` as a statement is unchanged. (*Changed in v0.4.29*)

## [0.4.28]

Bit operators, `and`/`or`/`not` that work element by element on arrays, image, sequence and token networks and training options for `sequential` models (`mlp_classifier` included), and event handlers that fire a set number of times.

### Added

- **`once` and `repeat=n`** on every `on` form (`on elapsed(t) once`, `on change(x), repeat=3`): the handler fires that many times in total, across `run_for` calls too. Without them it fires every time, as before. `on elapsedOnce(t)` is unchanged: once in each `run_for`. (*Added in v0.4.28*)
- **`as h`** after the event, the same as `name=h`; `on elapsed(t)` and `on elapsedOnce(t)` take a handle too. **`rearm(h)`** allows one more firing of a used-up handler. **`end on`** and **`end do`** close a handler. (*Added in v0.4.28*)

- **More `dense_layer` activations**: `"leaky_relu"` (with `alpha=`, default 0.01), `"gelu"` (tanh approximation), `"silu"`, `"tanh"`, `"sigmoid"`, beside `"relu"`/`"none"`. They are composed from operations autodiff already knows, and their forward values and gradients are tested against closed forms. `backend="pytorch"` and `engine="torch"` fits reject them with a clear error rather than ignoring them. (*Added in v0.4.28*)
- **`loss="huber"` (with `delta=`) and `loss="bce"`** (binary cross-entropy on raw logits) for `.fit` and `compile`; a plain label vector works for both. (*Added in v0.4.28*)
- **`batch_size=` and `shuffle=`** for `.fit`: minibatch training, one optimizer step per batch, reshuffled every epoch; `loss_history` keeps one entry per epoch. Without `batch_size=` nothing changes. (*Added in v0.4.28*)
- **`clip_grad=`** for `.fit`: global gradient-norm clipping. (*Added in v0.4.28*)
- **`sequential(layers, input=shape)`** accepts convolutional, recurrent and transformer layers, trained with the same `.fit` options as dense networks. Layers: `conv_layer`, `separable_conv_layer`, `maxpool_layer`, `avgpool_layer`, `global_avg_pool_layer`, `batchnorm_layer`, `layernorm_layer`, `residual_layer`, `rnn_layer`, `gru_layer`, `lstm_layer`, `embedding_layer`, `positional_layer`, `transformer_layer` (with `causal=`), and `dense_layer(units)`. Every backward pass is checked against finite differences. CPU only. (*Added in v0.4.28*)
- **`vgg_net`, `resnet`, `xception_net`**: small untrained image classifiers built from those layers (no pretrained weights). (*Added in v0.4.28*)
- **`example_codes/deep_learning_zoo.qu`**: CNN, VGG-, ResNet-, Xception-style, RNN, GRU, LSTM, transformer and a regression, each scored on held-out data.

### Fixed

- **`restart(h)` on a removed `on` handler** did nothing; it is now an error, like `start(h)`. A removed plain timer can still be restarted. (*Fixed in v0.4.28*)
- **`and`, `or` and `not` on arrays answered one `true`/`false`**: `[true,false] or [false,false]` was `true`, and `s[a or b]` then picked sample 1. They now work element by element with the shape, broadcasting and length rules of `>`; single values still short-circuit. (*Fixed in v0.4.28*)
- **`s[[true,false,false]]` selected `[20,10,10]`** (elements 1, 0, 0). A literal made only of booleans (values, comparisons or names holding them) is now a mask and selects `[10]`. (*Fixed in v0.4.28*)

### Changed (may break scripts)

- **`not x` on an array is an array.** `if not (x > 0)` now asks "is any element not positive", where it asked "is none positive": write `if not any(x > 0)` for that. `not []` is empty (so false in `if`): test emptiness with `len(x) == 0`. (*Changed in v0.4.28*)
- **`a and b` / `a or b` with an array is no longer a `bool`**, and `if` on the result asks whether any element is true. Two arrays of different length are an error. (*Changed in v0.4.28*)
- **A matrix as a condition is an error.** `if`, `elseif`, `while`, `until`, `wait until`, `select case` guards and `c ? a : b` on a matrix with more than one element ask for `any(...)` or `all(...)`; they used to take any non-empty matrix as true. Vectors and 1x1 matrices behave as before. (*Changed in v0.4.28*)
- **Boolean literals are masks.** `[true,false]` prints `[T, F]`, has type `mask` and is written to JSON/XML as true/false (CSV still writes 1/0); its elements, `for` items and `first`/`last` are `true`/`false`; `if [false,false]` is now false. Arithmetic, `sum`, `mean`, `==` and filters still read it as 1/0. Mixed `[true, 2]` and 2-D literals stay numbers. `[x > 0, y > 0]` now joins into one mask, and `[x > 0, 5]` into numbers (both were lists). (*Changed in v0.4.28*)
- **`once` and `as h` in an `on` header are modifiers.** `on change(x) once` without `do` named the new value `once`; `on <condition> as name` was a cast in the condition. Both now count or name the handler, and `once`/`as h` written after `do` is a parse error. (*Changed in v0.4.28*)
- **`bitshift` reports overflow** like `<<`, instead of wrapping; non-whole values are errors. (*Changed in v0.4.28*)
- **`xor(a, b)` on whole numbers is the bit XOR** (`xor(6, 3)` is `5`, was `false`; `xor(1, 0)` is `1`, was `true`), matching the new operator. `xor`, `nand` and `nor` work element by element on arrays. (*Changed in v0.4.28*)

### Added

- **`|`, `&`, `xor`, `<<`, `>>`**: bit operators on whole numbers and number arrays; logical on booleans and masks. Non-whole numbers, `nan`, negative shift counts, results past 2^53 and true/false mixed with a single number are errors. (*Added in v0.4.28*)
- **`&&` and `||`**: `and`/`or` for single values only; an array is an error. (*Added in v0.4.28*)
- Precedence: `<<` `>>`, then `&`, then `|` bind tighter than comparisons, so `x & 1 == 0` means `(x & 1) == 0`; `and`, `xor`, `or` bind looser. `a > 1 & b < 3` is a parse error asking for parentheses. (*Added in v0.4.28*)

## [0.4.27]

React to a value instead of polling it, and run timers against the wall clock with the lateness measured.

### Added

- **`on change(x) [do] [v] ... end`** runs when `x` (a variable, field or element) gets a different value, right after the statement that changed it; no `run_for` needed. (*Added in v0.4.27*)
- **`on <condition> [do] ... end`** runs when the condition turns from false to true. A condition that is not a single true or false is an error. (*Added in v0.4.27*)
- Handler options **`name=h`** (then `pause(h)`, `start(h)`, `stop(h)`, `remove(h)`), **`reentry="error"|"ignore"`** and **`now=true`**. (*Added in v0.4.27*)
- **`run_for(d, realtime=true)`** follows the wall clock and prints mean and maximum start lateness, late firings and skips; **`overrun="run"|"skip"|"error"`** chooses what a body that cannot keep up does. `run_for_stats()` gains `missed`, `skipped`, `skipped_per_timer`, `skipped_times` and `overrun`. Soft real time only. (*Added in v0.4.27*)
- **A script that ends with timers no `run_for` drove now prints a warning** (not in the REPL or notebooks). (*Added in v0.4.27*)

### Changed

- The unimplemented specification forms `on signal`, `on connect`, `on key`, `on watch`, `on step`, `on overrun`, `on fault` and `on disagree` now say they are not implemented, and the specification marks them. (*Changed in v0.4.27*)

## [0.4.26]

Operations on a signal keep what it knows about itself (rate, time origin, unit, calibration), and signals that do not share a time axis no longer combine silently.

### Changed (may break scripts)

- **Combining two signals with different start times is an error**, like the different-rate error: arithmetic and comparisons, `beamform`, the two recordings of `transfer_function`/measured `impedance`, and multi-channel audio writes. Starts within 1% of a sample count as equal, and a signal that never set an origin starts at 0. Because slices now keep their true origin, `s[0:99] - s[100:199]` is such a case: use `b = set_start_time(b, a.t0)` to pair them sample for sample. (*Changed in v0.4.26*)
- **`+`/`-` of two signals in different units** (`V` and `Pa`, or `V` and `mV`) is an error naming `convert_unit`. (*Changed in v0.4.26*)

### Fixed

- **Operators dropped the start time, unit and calibration**: `(b*2).t` and `(b+b).t` restarted at 0. Now, by operation (*Fixed in v0.4.26*):
  - `* / + -` with a number, and `-s`: origin, unit and calibration kept; the calibration composes the gain or offset, as `apply_gain`/`apply_offset` do.
  - `+ - * /` with an array, `mod`, `abs`, `round`, `floor`, `ceil`, `fix`, `wrap`: origin and unit kept, calibration dropped.
  - `s*s`, `s/s`, `s^2`, `k/s`: origin kept, no unit.
  - `s+s`, `s-s`: unit kept; calibration kept only if both are identical with no offset.
  - Slices, `cut`, `blocks`: the origin moves to the first selected sample; unit and calibration kept; markers and regions are limited to the window.
  - `sosfilt`, `filtfilt`, `filter_ba`, `resample_to`, `upsample`, `downsample`, `resample_int`, `real`: everything kept.
  - `block_process`/`process`: origin kept; unit and calibration come from the signals the blocks return.
  - `zeros_like`: origin kept.
- **A stepped slice kept the original rate**: `s[0:2:20]` claimed `Fs`, so its `.t` ran at half the true spacing. It now reports `Fs/step`, dated at its first sample (no anti-alias filter; use `downsample` for that). The same holds for an index list or mask that selects every k-th sample. A selection that is not uniformly sampled forwards in time (descending, repeated or irregular indices, a mask with uneven gaps) now returns a plain vector instead of a signal with a false rate. (*Fixed in v0.4.26*)
- **`s *= 2`, `s += t` on a signal** failed with "expected a number, found signal". (*Fixed in v0.4.26*)
- **`signal(s)`** on a signal relabelled it to 1 Hz; it now returns `s`. **`pwm(s, carrier_freq)`** with a signal modulator used 1 Hz; it now uses the signal's rate. (*Fixed in v0.4.26*)
- **`set_start_time`** left markers and regions at their old times; they now move with the samples. (*Fixed in v0.4.26*)
- **Generators ignored their parameter names**: `sine(10, fs=100, n=5)` failed with "outside (0, Nyquist)". `sine`, `multisine`, `chirp`/`sweep`, `square`, `sawtooth`, `triangle`, `pwm` and `impulse` accept them by name. A non-numeric `sine`/`chirp`/`multisine` argument is now an error instead of silently becoming a default. (*Fixed in v0.4.26*)

## [0.4.25]

Archives and compressed files: zip, tar, 7z, gzip, bzip2, xz, zstd and brotli, read and written, with the safety checks built in.

### Fixed

- **`fit(..., loss="cross_entropy")` with a plain label vector**: `mlp_classifier(2, [8], 2).fit(X, [0, 1, 1, 0], loss="cross_entropy")` silently trained against the wrong loss. The loss expects one-hot rows, and a length-`n` label vector was broadcast down the rows of the `n x n_classes` log-probabilities, so the loss sat at `ln(n_classes)` (0.6938 for two classes) and nothing was learned. `fit` now converts a vector (or `n x 1` column) of 0-based class indices to one-hot rows, using the last dense layer's width as `n_classes`; explicit one-hot rows work as before and give identical results. A label that is not an integer in `0 .. n_classes-1` is an error naming the range. The XOR example in the book now goes `0.7699 -> 0.6288`. (The matrix-vector `broadcast` warning is deliberately untouched; it is what exposed this.) (*Fixed in v0.4.25*)

### Added

- **`extract(archive, dest)`**, **`archive(path, sources)`**, **`list_archive(path)`**, **`read_entry(archive, member)`**, **`append_entry(archive, sources)`** and **`verify_archive(path)`**. One verb family over every format; the format is taken from the file's first bytes, then its extension, then `format=`. `list_archive` returns a table (`name`, `kind`, `size`, `csize`, `mtime`, `crc`, `attrs`, `raw_name`, `method`, `encrypted`); `extract`, `archive` and `append_entry` return one row per member (`member`, `dest`, `status`, `reason`, `size`) so the REPL shows what happened. (*Added in v0.4.25*)
- **`gzip`/`gunzip`, `compress_bytes(x, format)`/`decompress_bytes(x)`** for text, byte vectors and files (`file=`, `out=`), in gzip, bzip2, xz, zstd and brotli. (*Added in v0.4.25*)
- **`archive_defaults(...)`**: set `level`, `max_uncompressed_bytes`, `max_members`, `max_ratio`, `overwrite`, `preserve_times`, `preserve_perms`, `allow_symlinks` or `encoding` once per script; `archive_defaults()` shows them, `reset=true` clears them. (*Added in v0.4.25*)
- **Transparent reading.** `read_all_text`, `read_csv`, `load` and `read_mat` accept `data.csv.gz` (also `.zst`, `.xz`, `.bz2`, `.br`; exactly one suffix is stripped) and `zip://archive.zip!/inner/data.csv`. A name that lies about its codec is read by its bytes and warned about; `.tar.gz` is an archive and says which function to use. (*Added in v0.4.25*)
- **Options**: `format=`, `level=`, `password=` (read zip ZipCrypto/AES and 7z; explicit argument only), `filter=`/`only=` (a name pattern, a list of them, or a function `(name) := ...`), `overwrite=`, `dry_run=`, `preserve_times=`, `preserve_perms=`, `allow_symlinks=`, `encoding=`, `max_uncompressed_bytes=` (default 1 GiB), `max_members=` (default 10000), `max_ratio=`, `progress=` (a function `(done, total, member, status)`), `base=`, `data=` (in-memory members). (*Added in v0.4.25*)

### Safety

- Member names that would leave the destination (`..`, absolute paths, drive letters, UNC paths, backslash variants) refuse the whole archive; there is no option to override this. Duplicate paths (`a` and `./a`), a bad CRC, a truncated archive, an encrypted member without a password (and, separately, a wrong password) and an unsupported compression method are errors that name the member and the remedy; an unsupported method is never passed through undecoded.
- Decompression bombs stop mid-stream when the cumulative count passes `max_uncompressed_bytes`; the partial member is removed.
- Nothing is overwritten silently (`overwrite=false` skips and reports); device nodes and FIFOs in a tar are never created; symbolic links are skipped unless `allow_symlinks=true`, and one that points outside the destination is skipped with a warning.

### Build

- New crate `qu-archive` (pure Rust: `zip`, `tar`, `flate2`, `bzip2` with `libbz2-rs-sys`, `lzma-rust2`, `ruzstd`, `brotli`, `sevenz-rust2`), so the Windows build stays self-contained. Writing zstd uses one speed (about `zstd -1`).

## [0.4.24]

Paths and plain-text files: Git-Bash paths work on Windows, text files say what encoding they are.

### Added

- **`/c/Users/me`, `/cygdrive/c/Users/me` and `//c/Users/me` are paths on Windows.** Every builtin that opens, writes, lists, globs, copies, moves or checks a file understands them (`savefig`, `read_csv`, `read_all_text`, `write_text`, `list_dir`, `glob`, `copy_file`, `mkdir`, `exists`, ...); a Qu script no longer fails with "the system cannot find the path specified" when the path came from a Git-Bash session. Relative paths, `C:/...`, `C:\...` and `\server\share` are used as written; `/cx/y` is a folder, not a drive; other operating systems are unchanged. The translation happens when the OS is asked, so the string a script holds and prints is what it typed. `/tmp` and `/mnt/c/...` are deliberately not translated (the file-io chapter says why). All file access in the interpreter now goes through one wrapper, `qfs`, so the next path convention is one edit. (*Added in v0.4.24*)
- **`exists(path)`**: true for a file or a directory. (*Added in v0.4.24*)
- **`path_is_absolute(path)`** and **`path_split_ext(path)`** (returns `(root, ext)`, extension without its dot). The rest of the path family already existed (`path_name`, `path_stem`, `path_extension`, `path_parent`, `path_join`, `path_normalize`, `path_absolute`, `path_relative_to`); the Python and MATLAB spellings (`basename`, `dirname`, `splitext`, `relpath`, `fileparts`, ...) now answer with a hint naming the Qu function. (*Added in v0.4.24*)
- **`write_atomic(path, s)`**: writes a temporary file in the same folder and renames it over `path`, so a reader or a crash sees the old content or the new content, never half of each. (*Added in v0.4.24*)
- **`splitlines(s, [keepends=false])`**: splits on `\n`, `\r\n` and `\r`; `keepends=true` keeps the terminators so the pieces join back to the original. (*Added in v0.4.24*)
- **`encoding=` and `errors=` on `read_all_text`, `write_text`, `append_text`, `append_all` and `write_atomic`**: `"utf-8"`, `"utf-8-sig"`, `"utf-16le"`, `"utf-16be"`, `"utf-16"` and `"latin-1"`; `errors="replace"` substitutes instead of failing. (*Added in v0.4.24*)

### Changed

- **`read_all_text` no longer turns bad bytes into U+FFFD silently, and honours a byte-order mark.** A UTF-8 or UTF-16 BOM is removed (before, a UTF-8 BOM stayed in the text as U+FEFF and broke `starts_with` and CSV header matching, and a UTF-16 file read as garbage). Bytes that are not valid UTF-8 are an error naming the byte offset and suggesting `encoding="latin-1"` or `errors="replace"`. A script that relied on the old lossy reading adds `errors="replace"`. A non-string path is now an error instead of being read as the text of the value. `fopen` in text mode is unchanged. (*Changed in v0.4.24*)
- `write_text` / `append_text` return the number of bytes actually written (BOM and encoding included; for plain UTF-8 text the same number as before). (*Changed in v0.4.24*)

## [0.4.23]

Combinatorics and functional basics, in the flat builtin namespace.

### Added

- **`permutations(xs, [k])`, `combinations(xs, k)`, `powerset(xs)`, `cartesian(a, b, ...)`**: every ordering, subset, subset-of-any-size and product, as a list of rows in lexicographic order of input position. Elements are told apart by position, not value (`permutations([1, 1])` has two results). A numeric vector gives vector rows; anything else gives list rows with the elements untouched. `k > length(xs)` is an error, as in `nchoosek`. Options: `first=n` (only the first `n` results, instant even when the whole answer is huge) and `max=` (raise the explosion guard). A result over 10 million rows is refused before anything is generated, with the count in the message. (*Added in v0.4.23*)
- **`n_permutations(n, [k])`** counts ordered selections exactly (error above `2^53`, like `nchoosek`), and **`combinatorics_limit([n])`** reads or sets the script-level default for the guard (returns the previous value). (*Added in v0.4.23*)
- **`flat_map(xs, f)`**: map then concatenate one level; a function result that is not a list or vector is an error naming the element. (*Added in v0.4.23*)
- **`compose(f, g, ...)`** (right to left, as in maths), **`partial(f, a, ...)`** and **`memoize(f)`** return function values that work anywhere a function is accepted, and take lambdas, user functions and builtin names alike. `cache_info(g)` and `cache_clear(g)` inspect and reset a memoized function. `product` is unchanged. (*Added in v0.4.23*)
- Demo: `catalog/qu_combinatorics.qu`.

## [0.4.22]

Broadcasting a plain vector against a matrix now follows MATLAB and NumPy. Changes numbers on purpose; the warning says so.

- Changed (changes numbers): **a plain vector next to a matrix in an elementwise operator is a row.** `[1,2;3,4] + [10,20]` was `[11,12; 23,24]` (the vector read as a column) and is now `[11,22; 13,24]`. It applies to `+ - .* ./ .\ .^ mod`, the comparisons, and the two-argument builtins that share the helper (`max`, `min`, `clip`, `atan2`, `hypot`, `rem`, `maximum`, `minimum`), in either operand order, and to the gradient of a vector added to a square matrix (`param`/`grad`). Only the square case changed: a vector whose length equals the column count of a non-square matrix was already a row. The run prints a warning once (`ignore warning broadcast` silences it) that says the vector is now a row and how to get a column. (*Changed in v0.4.22*)
- Fixed (changes numbers): **`dense(x, w, b)` added the bias along the wrong axis when the batch size equalled the output size.** With 2 samples and 2 outputs the bias `b = [0.1, -0.1]` went to sample 0 and sample 1 instead of output 0 and output 1 (so the Book's `dense` example printed `relu: [1, 1.4; 0, 1.25]`; it is `[1, 1.2; 0.15, 1.25]`), and the gradients followed the same wrong axis. The bias is one value per output channel in every case now. `dense` does not print the broadcast warning for this: it never asked for a column. A bias whose length is the batch size rather than the output size still reads as a column and warns. (*Changed in v0.4.22*)
- Changed (new warning, same result): **a plain vector whose length matches the matrix's rows but not its columns** (`[1,2,3;4,5,6] + [10,20]`) cannot be a row; it is still read as a column, as before, and now says so once per run instead of doing it in silence. A matrix that is itself one column (`X*beta + noise`, `A*x - b`) is exempt: the vector is read as a column and the result stays `(n,1)`, with no warning. NumPy and MATLAB would give `(n,n)` there; write the vector as a row (`v.T.T`) for that. (*Changed in v0.4.22*)
- Changed: **a failed elementwise broadcast against a plain vector explains itself.** `[1,2,3;4,5,6] + [1,2,3,4]` still reports `shapes (2x3) and (4x1) do not broadcast`, and now adds that a plain vector is read as a row (so it needs 3 elements here) and that `[a, b].T` is the column spelling. (*Changed in v0.4.22*)
- Unchanged, now pinned by tests: matrix products and solves (`A * v`, `A \ b`, `solve`, `lstsq`) read a plain vector as a column; scalars; explicit `(n,1)`/`(1,n)` matrices (`[a,b].T` is a column; `(N,1) + (1,M)` expands to `(N,M)`).
- Docs: the language reference (§9, §14) and Book 1 no longer say a plain vector "defaults to a column" at a matrix boundary, and no longer call the literal `[1; 2; 3]` a column vector: it is a plain vector, exactly like `[1, 2, 3]`; a column is `[1, 2, 3].T` or `u as vector(3, 1)`.
- Catalog and examples: scripts that built a phase or frequency vector now declare it `as vector(K, 1)`, as the others already did. Their output is unchanged; without it they would have warned. `benchmarks/perf-0.4.9/bench.qu`'s `M + r + cc` used `randn(1, n)` and `randn(n, 1)`, which are both plain vectors (only `zeros`/`ones` keep a `(n,1)` shape), so its "row plus column" was two columns before and two rows now; `cc` is now `randn(2000, 1).T`, a real column.

## [0.4.21] - 2026-12-05

Qu returning plausible wrong answers without a word: the cases found by the domain audit. Several change numbers or output on purpose; each is listed.

- Fixed (changes numbers): **the four resamplers were wrong at large ratios and delayed.** `resample_int(x, 147, 160)` (48 kHz to 44.1 kHz) returned a unit tone with peak 4.5: the fixed order-60 filter let the images through. `resample_int`, `upsample`, `downsample` and `resample_to` now share one polyphase resampler: the filter is sized from the ratio (half-length `10*max(L, M)`, as `scipy.signal.resample_poly`; `L` and `M` are reduced by their gcd first), the passband gain is 1, the output is **time-aligned with the input** (it used to be delayed by `order/2` samples: 30 for `resample_to`, `upsample` and `resample_int`, 15 output samples for `downsample(x, 2)`), and memory is O(length) (`resample_int` on 10 minutes of 48 kHz audio at 147/160 asked for 33.8 GB and aborted the process; `resample_to` took 24 s for 10 s of audio, now milliseconds). `order=` still works (now meaning the FIR order at the upsampled rate); new options `window=` ("kaiser" default, "hamming", "hann", "blackman") and `fir=` (your own odd-length lowpass). Default window is Kaiser (beta 5), no longer Hamming. Output lengths are unchanged. (*Changed in v0.4.21*)
- Changed: **defining a function with a builtin's name now warns.** `function rms(x) return 42 end function` made every later `rms(...)` answer 42 in silence. The user function still wins (unchanged); the script now prints one warning per name, and `ignore warning rms` before the definition silences it for a deliberate override. (*Added in v0.4.21*)
- Changed (behaviour change): **`{3}`, `{2,}` and `{2,5}` in a plain string literal are kept literally** instead of interpolated, so `regex_match("123", "^\d{3}$")` works. `"{3}"` used to print `3`; it now prints `{3}`. `"{x}"`, `"{3 + 1}"` and `{{`/`}}` are unchanged. (*Changed in v0.4.21*)
- Fixed (changes output): **very large numbers print in exponent form.** `print(1e25)` printed `10000000000000000905969664`; it now prints `1e+25` (shortest round-trip digits, signed exponent of at least two digits, as Python's repr). From `1e16` up; whole numbers below that print as before. Tiny numbers now use the same two-digit exponent: `1.5e-7` prints as `1.5e-07`. `print`, `str`, `disp`, `{x}` and `tex` agree; `{x:.2f}` and other explicit specs are untouched. (*Changed in v0.4.21*)
- Fixed: **`randi(10, 5)` is an error** instead of returning 10: a range with `lo > hi` stops and names the spelling (`randi(1, 10, 5)`); `randi(6)` points to `randi(1, 6)`. (*Changed in v0.4.21*)
- Fixed: **`zeros`, `ones`, `rand`, `randn` refuse more than two sizes** (`zeros(2, 3, 4)` used to return a 2x3 matrix): "N-d arrays are not supported". (*Changed in v0.4.21*)
- Fixed: **`fft`, `ifft`, `rfft`, `dct`, `idct` and `conv` refuse a true matrix** instead of flattening it into one long signal; the error says to apply the function one column at a time. A column or row stored as a matrix is still a vector. The new error caught two course pages (DSP lessons 6 and 17) that built a signal with `cat(1, a, b)` (which stacks rows into a 2xN matrix; `cat(2, a, b)` concatenates) and drew the spectrum of the interleaved samples; both now use `cat(2, ...)`. (*Changed in v0.4.21*)
- Fixed: **extra positional arguments to `graph`, `add_node`, `add_edge`, `has_edge`, `neighbors` and `shortest_path` are an error.** `add_edge(g, "a", "b", 5)` used to build an edge of weight 1; the weight is `weight=5`. (*Changed in v0.4.21*)
- New: **thousands separators in format specs**: `{x:,.2f}` is `1,234,567.89`, `{n:_d}` is `1_234_567` (the flag used to be dropped silently). (*Added in v0.4.21*)
- New: **`minimize(f, x0, grad=g)` takes the gradient as a function value** (it needed `grad="g"`; the string still works), and **`welch`/`periodogram` take `window=` as a vector** (e.g. `window=hann(256)`). (*Added in v0.4.21*)

## [0.4.20] - 2026-12-05

- Faster: **`substr`, `left` and `right` no longer copy the whole string per call.** On a 1.3-million-character text, 2000 calls of `substr(big, i, 1)` took 3.3 s; they now take 0.05 s (ASCII text is sliced by byte, other text is walked only up to the slice; answers are identical, checked on accented and CJK text and at the edges). Measured on one machine, interleaved, noisy. `len(big)` and `substr` still count characters on every call (about 30 microseconds on that text); a cached length is not done.
- Faster: **long text is shared instead of copied.** Reading a variable that holds a string, passing it to a builtin (`len`, `substr`, `starts_with`, ...) or assigning it to another name used to copy the whole text each time, so a loop over a megabyte of text did quadratic work. The text is now shared (a read is a pointer copy) and only a builtin that produces new text builds new text. No behaviour change: strings were already immutable, and every result is byte-identical.

## [0.4.19] - 2026-12-05

- New: **callable interpolants** `pchip(x, y)`, `cubic_hermite(x, y, dydx)` and `cubic_spline(x, y, [bc=], [slopes=])` (*Added in v0.4.19*), with `interp_eval(p, xq, [deriv=])`: each returns a function you call (`p = pchip(x, y)`, `p(0.5)`, `p([0.1, 0.2])`) rather than one builtin with a method switch, the way SciPy's interpolators work. `pchip` is shape-preserving (monotone on monotone data, flat runs stay flat); `cubic_hermite` honours the slopes you give; `cubic_spline` defaults to not-a-knot and also offers `"natural"` and `"clamped"` end conditions. All extrapolate with the end cubic unless `extrapolate=false` (then `NaN`). Checked against closed forms: a cubic is reproduced to 1e-8 by not-a-knot and clamped splines and by Hermite with the true slopes (even outside the points), the natural spline is shown not to be exact, and `interp1` is unchanged (its `"spline"` is the natural spline and agrees with `cubic_spline(..., bc="natural")`).
- New: **`units("mechanical")`** and **`units()`** (*Added in v0.4.19*): a script declares which family of physical units it speaks. `units("electrical")` is today's behaviour exactly (bare `m` means milli) and is what a script that declares nothing gets, so no existing code changes meaning; `units("mechanical")` makes bare `m` mean metre and adds `kg`, `N` (`kN`, `mN`), `Pa` (`kPa`, `MPa`, `GPa`), `K` and `T` (`mT`, `uT`). `units()` returns the active domain; an unknown name is an error listing the valid ones. Derived dimensions check (`kg*m/s^2 = N`, `N*m = J`, `J/s = W`, `N/m^2 = Pa`; `3 N + 2 kg` is an error) and print with their name only while the domain is active. `clamp(70 N, -50 N, 50 N)` is `50 N`: `clamp` on three quantities now keeps the unit and checks the dimensions (it returned the bare number). `x in kN` converts, `20 degC + 5 K` is `25 degC`. One setting per run; an imported file's `units(...)` is undone when the import ends. Not included: `^` on a quantity, grams, the thermal and optical domains (add one by adding an entry to `UNIT_DOMAINS`).
- New: **`linearize(f, x0, [u0=], [step=])`** (*Added in v0.4.19*): the state-space linearisation of `x' = f(x)` (or `f(x, u)` with `u0=`) about an operating point, as a record `{A, B, f0}` (`f0 = f(x0, u0)` is the residual, zero at an equilibrium). Central finite differences of `f` itself, so a plant written with ordinary indexing (`x[0]`) works, which `jacobian`'s autodiff does not allow. The result feeds `lqr` directly (`lqr(s.A, s.B, Q, R)`). A non-finite value from `f`, a result whose length differs from `x0`, a non-numeric `x0`/`u0` or a bad `step` is an error that says which. Checked against a linear system (recovered to 1e-8) and a pendulum about its upright equilibrium (`A = [0 1; g/L 0]`, `B = [0; 1]`); accurate to about `step^2` for a nonlinear `f`, not exact.

## [0.4.17] - 2026-12-04

- New: **`lqr(A, B, Q, R)` and `care(A, B, Q, R)`** (*Added in v0.4.17*): the continuous-time linear-quadratic regulator and the algebraic Riccati equation behind it. `lqr` returns `{K, S, poles}` (control `u = -K x`); `care` returns the stabilising `S`. Solved by the matrix sign function of the Hamiltonian with Newton-Kleinman polishing, and returned only when the Riccati residual is below `1e-8` and every closed-loop pole is in the left half-plane; an unstabilisable/undetectable problem, a non-positive-definite `R` or mismatched sizes is an error that says so. Checked against closed forms (scalar case `S = 3`; double integrator `K = [1, sqrt(3)]`) and against the Riccati residual of a cart-pole. Continuous time only: no cross term, no `dlqr`.

## [0.4.18] - 2026-12-05

- New: **`import sim`, interactive simulations** (*Added in v0.4.18*). A module written in Qu and shipped inside the binary (the first one; `import sim` runs `engine/crates/qu-interp/stdlib/sim.qu`). You give `sim_new` a right-hand side and an initial state, add named controls (`toggle`, `slider`, `impulse`, `start`), signals, panels and scene shapes, and `sim_record` integrates with `ode45` and stores every sample. `sim_export_html` writes one self-contained animated page (engine-computed numbers only; the page has no equations and no integrator), `sim_save` / `sim_load` write and reopen a `.qusim` file, `sim_serve` turns the script into a small HTTP server so the page's Live tab is stepped by the running Qu process with the same `ode45` and the same right-hand side. Saved functions are not possible: a loaded simulation is re-run by binding functions again with `sim_attach`. Documented in the new chapter *Interactive simulations*, with its limits.
- New builtins **`save_sim(path, sim)` and `load_sim(path)`** (*Added in v0.4.18*): the `.qusim` file, versioned JSON in the same discipline as `.qufig` (unknown version, unknown or missing field, damaged JSON and inconsistent data are errors; `NaN`/`inf` survive; finite numbers round-trip bit for bit; a failed save writes nothing). `save_sim` is refused under `--sandbox`.
- New demos `catalog/qu_cart_pendulum.qu` (a cart balancing a four-link inverted pendulum: nonlinear plant with `ode45`, an `lqr` gain on the linearisation, a +-50 N force limit inside the integration, controller on/off, push and start tilt) `catalog/qu_mass_spring.qu` (a mass, a spring and a switchable damper), `catalog/qu_rlc_switch.qu` (a series RLC circuit with a switch), `catalog/qu_quarter_car.qu` (a quarter-car suspension over a bump) and `catalog/qu_bicycle.qu` (a kinematic bicycle model you steer), all written with `import sim` and no page code.
- `sim_bind(s, control, bindings)`: declarative input for the sim page's Live tab (keyboard, pointer events for mouse/touch/pen/touchpad, gamepad), e.g. `"key:ArrowLeft:+1:spring"`, `"pointer:drag-x"`, `"pad:axis0:inv"`. The grammar is validated per control kind on save. Tested with synthetic events only; no input hardware was used.

## [0.4.16] - 2026-12-02

- Qu Studio's AI Provider Settings: the Model box's suggestions are now **detected from the provider**. A "Refresh models" button (and an automatic fetch when the dialog shows a provider with a saved key) asks OpenAI (`GET /v1/models`) or Anthropic (`GET /v1/models`, paginated) which models the key can see, using the saved key (the dialog never receives it), and shows an honest status line ("12 models found" or "Couldn't reach the provider - showing built-in suggestions"). OpenAI's list is filtered by model name to plausible chat models (embeddings, speech, image, moderation, realtime/audio, search and legacy completion models are dropped) and sorted newest first; the filter is a heuristic, and a model you typed is never hidden. Detection needs a saved key; without one, or on any failure, the built-in suggestions are shown. Covered by unit tests against a local mock server; not tested against the live OpenAI/Anthropic APIs.

- Changed: **`figure()` keeps the look.** `theme`, `fontfamily`, `fontsize`, `figure_size` and `figure_background` now carry over to the next figure, as they already did across `show`, so a theme set once at the top styles every figure in the script (before, only the first one). Content is still cleared. Fixed with it: switching `theme(...)` now undoes the previous theme's serif font and dark canvas instead of keeping them; an explicit `fontfamily(...)`/`figure_background(...)` is left alone.

- In the interactive `qu repl`, `show` now displays the figure: it writes the figures finished since the last `show` as one self-contained HTML page in the temp folder, prints its path and opens it in your default browser (`QU_NO_BROWSER=1` prints the path only). In `qu run`, Studio and Jupyter `show` is unchanged.
- Qu Studio's Figures panel separates two choices that used to be one Screen/Publication toggle: a **Look** menu (Screen 1, 2, 3 = default, `grey`, `minimal` themes; Publication 1, 2, 3 = `publication`, `ieee`, `nature`; Window = `dark`; each written as the script's own `theme("...")` line, and an old `theme("publication")` reads as Publication 1) and an **Export as** menu (SVG, HTML page, LaTeX (TikZ), PDF -- the formats `savefig` writes) that opens the native save dialog; choosing Window pre-selects HTML page. No Slides or black-and-white look is offered (the engine has neither; the `bw` theme keeps coloured series). `qu run --emit-figure <path>` now picks the format from the extension (`.html`, `.tikz`/`.tex`, `.pdf`; anything else stays SVG), which Studio's export uses. See the new "Looks" section of the plotting chapter.

- New: **`.qufig`, a figure file you can edit later** (the counterpart of MATLAB's `.fig`). `savefig("x.qufig")` (and `qu run --emit-figure x.qufig`) writes the complete figure -- every panel, series with its data and style, axes, labels, legend, annotations, theme, fonts, background and size -- as versioned JSON (`{"qufig": 1, ...}`; `NaN` and infinities are kept), and the new builtin `load_figure(path)` (*Added in v0.4.16*) puts it back, so `title`, `legend`, `theme`, `plot` and the rest then edit it and `savefig("y.svg")` / `.pdf` / `.html` / `.tikz` re-export it. Round trip is exact: SVG, HTML, TikZ and PDF re-rendered from a loaded file are byte-identical to the originals for line, scatter, histogram, bar, multi-panel, twin-axis, log-axis, annotated, pie, heatmap, contour and image figures, in all nine themes and for a publication figure with embedded fonts. A newer format version, a damaged file, an unknown or missing field and a missing file are each an error that says so; `load_figure` sets aside a figure that already has content (like `figure()`), reading is allowed under `--sandbox` and writing is not. Qu Studio: **Export as > Qu figure (.qufig)** and an **Open figure** button (it opens a tab with `load_figure("<path>")` and runs it; the Look menu then writes its theme line below it). There is no click-to-edit of a loaded figure in Studio yet. See "Saving a figure you can edit later" in the plotting chapter.

- `import pdf` can find and repair a fillable form in which several separate fields share one name, so that typing in one box fills them all (what LaTeX/hyperref makes when different `\TextField`s are given the same `name=`): `pdf.form_fields` records gain `duplicate` (`true` for the second and later fields of a shared name; the widgets of one field are not duplicates), and the new `pdf.fix_field_names(src, [names=], [from_labels=false], [out=])` gives every duplicate a unique name (`GivenName`, `GivenName_2`, ...) in reading order, or names every field from a list or, as a heuristic, from the text above its box. Changed: `pdf.fill_form` now refuses a name that belongs to several separate fields and points at `pdf.fix_field_names`; `all=true` fills every field of that name, which is what it did silently before.

- Website redesign, ready for its own domain (https://qu.kallelay.com/): a new home page whose three examples are real programs run by the site build, shown with their printed output and the figure they drew; one header and footer on every page with keyboard-accessible mobile navigation and a light/dark toggle; instant search over every function, chapter, section and demo (Ctrl+K or `/`); documentation with a chapter list, an on-this-page rail, previous/next links, copy buttons on code and rendered maths; a Download page that offers the right installer for the visitor's system. Every page now carries its own title, description, canonical URL, Open Graph and Twitter card and structured data, and the build writes `sitemap.xml`, `robots.txt` and a `404.html`, all from one `SITE_URL` (`tools/site/finish_site.sh`, run last by `tools/build_site.sh`).

## [0.4.15] - 2026-12-01

- Fixed: a function that changed a top-level variable without declaring it `global` (an element write such as `w[0] = 9`, `w += 1`, `w = append(w, 4)`, `@w.sort()` and similar) left the caller's variable holding `false`. The function now works on its own copy and the caller's value is unchanged; with `global` the write goes through as before. 0.4.14 and at least 0.4.10 are affected.
- Website: it showed version 0.3.0 and a changelog ending at 0.4.8; the version is now stamped from the build. The phone layout is fixed and `llms.txt` is on the site.
- New one-call helpers, thin wrappers that choose nothing by looking at the data: `evaluate(y_true, y_pred, [kind=])` (the classification or regression metric record; the inference rule is the one `knn_model` uses, printed, and overridable with `kind=`), `signal_summary(x, fs)` (duration, mean, std, RMS, extremes, dominant frequencies, and a noise / SNR estimate that assumes white noise) and `denoise(x, [method="savgol"])` (`"savgol"`, `"median"`, `"moving_average"` or `"lowpass"` with `cutoff=` and `fs=`).

- New ML builtins: `lasso_model(X, y, alpha)` and `elastic_net_model(X, y, alpha, [l1_ratio=0.5])` (scikit-learn's objectives, coordinate descent; the same `predict`, `score` and `save`/`load` support as `ridge_model`), `agglomerative(X, k, [linkage="ward"])` (single, complete, average, ward), `mean_shift(X, bandwidth)`, `polynomial_features(X, [degree=2], [bias=false])`, `log_loss(y_true, p)`, `balanced_accuracy(y_true, y_pred)` and `classification_report(y_true, y_pred)` (a per-class precision / recall / F1 / support table).

- New signal builtins: `istft(S, [hop], [length=])`, the exact inverse of `stft` (weighted overlap-add; any hop below `nfft`), `fftshift` and `ifftshift` (vectors and matrices, `axis=`), `envelope(x)` (magnitude of the analytic signal) and `phase_delay(filt, [n])`, with `group_delay`'s arguments.

- An unknown function with a familiar SciPy, NumPy or scikit-learn name (`savgol_filter`, `convolve`, `linear_regression`, `accuracy_score`, `arange`, ..., and near-names in the `pdf` module such as `pdf.text`, `pdf.split` and `pdf.to_images`) now says what Qu calls it and how to call it, in the error and in `help(name)`. `import signal`, `import ml`, `import numpy` and the like now say that no import is needed. The standard-library overview has a "Coming from SciPy / scikit-learn" table.

- New clustering and model-selection builtins: `silhouette(X, labels)` (per-sample silhouette values in [-1, 1], Euclidean; a singleton cluster scores 0 as in scikit-learn), `silhouette_score(X, labels)` (their mean) and `learning_curve(fit, X, y, [extra...], [sizes=], [folds=5], [seed=], [metric=])`, which takes `cross_val`'s arguments and returns the training and validation score (mean and std over the folds) at each training-set size, so a learning curve is two `plot` calls.
- New data-preparation builtins: `one_hot(labels)` (a `{matrix, classes}` record, numbers or strings), `label_encode(labels)` (`{codes, classes}`) and `label_decode(codes, classes)`, `fillna(x, value)` and `impute(x, "mean" | "median" | "most_frequent" | "zero")` for vectors and matrices (column-wise, `NaN` is the missing marker; an all-`NaN` column is an error, not a silent `NaN`), and `sortperm(x, [desc])`, the indices that sort `x`, stable in both directions (unlike `argsort(x, true)`, which reverses ties).
- `import pdf` can analyse page content: `pdf.objects(src, page)` (text runs, images and painted paths with boxes, fonts, colours and visibility), `pdf.content_box(src, page, [method=])` (the tight box of what is visible, ignoring white and invisible paint; `method="render"` bounds the rendered pixels with PDFium), `pdf.crop_to_content(src, [pages], [padding=], [method=])` (auto-crop by setting `/CropBox`), `pdf.page_size(src, page)` and `pdf.fonts(src)`.
- Every `pdf` function that builds one PDF takes `out="file.pdf"` to write it as well (the return value stays the bytes; the sandbox refuses `out=`, `--dry-run` skips the write, file history keeps the old version), and `pdf.delete_page` and `pdf.rotate_page` accept a vector of pages.
- New in `import pdf`: `pdf.compress(src)` (drops unused objects and deflates streams; images are not downsampled; never returns a larger file), `pdf.from_images(list, [dpi=150])` (one page per picture, JPEG files embedded unchanged) and `pdf.watermark(src, text, [opacity=0.3], [angle=45], [size=], [color=], [pages=])` (a transparent diagonal stamp, upright on rotated pages).
- New in `import pdf`: `pdf.form_fields(src)` and `pdf.fill_form(src, values)` (text, check box, radio and choice fields; an unknown field name is an error), and `pdf.encrypt(src, password, [owner=])` / `pdf.decrypt(src, password)` (AES-256).
- Changed: a PDF that needs a password was read as an empty document (`pdf.page_count` 0, `pdf.extract_text` `""`); the `pdf` functions now refuse it and say to use `pdf.decrypt`, except `pdf.info`, which reports `encrypted` with `pages` `none`. `pdf.info(...).encrypted` is now `true` for files restricted by an owner password only.
- Security: the engine no longer links `zip` 8.6.0 (zip-cloaking advisory GHSA-m665 and the `extract` symlink advisories). `candle-core` moves to 0.11.1, which uses `zip` 9, and `umya-spreadsheet` (xlsx reading and writing) is vendored with only its `zip` requirement and one name lookup changed so it uses `zip` 9 as well; every `zip` in the engine is now 9.5.1. Building the engine now needs a recent Rust (tested with 1.100.0; `candle-core` 0.11.1 does not compile on 1.93).

## [0.4.14] - 2026-11-16

- Assigning a matrix into a block of another matrix (`M[0:1, 0:1] = A`, also `+=` and into complex matrices) wrote the block transposed, silently: the target cells were visited row by row but the source was read column by column. A square or rectangular block now lands exactly as written; single-row, single-column and element assignment were never affected.

- Qu Studio's Loop tab gains **environments** and **plugins**. Nine ready environments (DC motor speed and position, mass-spring-damper, inverted pendulum on a cart, cruise control, two tanks, room heating with a delay, 1-D quadcopter altitude, magnetic levitation) each load a plant, a controller, a setpoint, a sample time and a stated tolerance in one pick, and say what to try; the unstable ones are stabilised by observer-based state feedback written in plain Qu. Plugins are small named Qu snippets hooked into the loop at the reference, sensor, monitor, actuator or disturbance point (seeded noise, delay, ADC quantisation, saturation, rate limit, dead zone, step/pulse/sine load, reference filters, a metrics recorder, a watchdog that stops the run, or your own, checked by running it). Each appears in the generated script as a commented block with its own `lpN_` names. See the new Loop tab chapter in the book.

- New matrix-property builtins: `eps()` / `eps(x)` (machine epsilon and float spacing, a function because `eps` is a common variable name), `hilb(n)` and the exact integer `invhilb(n)` (n up to 12), the predicates `issymmetric(A, [tol])`, `isposdef(A)`, `isdiag`, `istril`, `istriu`, `isbanded(A, lower, upper)` and `bandwidth(A)` (a `{lower, upper}` record), `rcond(A)` (1-norm reciprocal condition number, exact up to 300 rows and the Hager / Higham estimator above) and `svdvals(A)`; `norm(x, p)` now takes `p` = 1, 2, `inf`, `"fro"` for matrices and 1, 2, `inf`, `-inf`, 0, any `p >= 1` for vectors, and `cond(A, p)` takes 1, 2, `inf`, `"fro"`. The one-argument `norm` and `cond` are unchanged.

- `accuracy(y, p)` and `cross_val(..., metric="accuracy")` gave wrong scores for classes numbered 2 and up: any prediction other than exactly 0 or 1 was thresholded at 0.5 as if it were a score, so every correct "2" counted as a miss (five of six right scored 0.5, and a perfect 3-class kNN scored 0.667 under `cross_val`). With 0/1 labels the behaviour is unchanged (scores are cut at `threshold`, default 0.5); with any other labels predictions are compared as class labels, and `threshold=` is refused there.

- The beamformer example in the signal-processing chapter now runs (it used syntax Qu does not have).

- Qu Studio: new **Fit** tab, a front end that writes ordinary Qu. *Fit* mode fits `y(x)`, surfaces `z(x, y)` and several signals against time (separately, jointly with shared parameters, or as an ODE integrated with `ode45`) with 17 built-in models or a typed custom expression, through `least_squares`: standard errors, 95 % intervals, R2, AIC/BIC, residual diagnostics, weights, Huber/bisquare robust fitting, bounds, fixed parameters, multi-start, a confidence band, and a ranked comparison of several models on the same data. *Solve equations* mode finds roots (`roots` for polynomials, a sign-change scan with `fzero` otherwise), solutions of `f(x) = g(x)`, extrema and inflections, and systems of up to four equations (`solve` when linear, `fsolve` with optional multistart otherwise). Typed expressions go through one allow-listed parser and are re-written from the parse, never pasted into the script.

- Qu Studio: new **Linear Algebra** tab. Enter matrices (a spreadsheet-style grid, seeded and classic builders such as Hilbert, Vandermonde and 1-D Poisson, pasted text, a CSV file or a session variable) and it solves `A x = b` with an advisor that picks the method from the measured structure (Cholesky, LU, QR, SVD, `lstsq`, `sparse.cg`, `sparse.gmres`) and says why, warns when the matrix is ill-conditioned and offers Tikhonov or truncated SVD; it also does decompositions, properties, least squares by normal equations vs QR vs SVD, matrix functions and equations, and eigenproblems. Every result is checked, and every number comes from one generated Qu script you can copy, edit and re-run.

- Qu Studio: the ML tab is now a Machine Learning lab (data from a built-in example, CSV, session variable or pasted text; column types, one-hot or label encoding, missing-value and scaling choices; classification, regression, clustering, PCA / t-SNE and isolation-forest anomaly detection; hold-out or k-fold evaluation with confusion matrix, ROC / PR, permutation importance, residuals and learning curve; Tune with `grid_search`; "Compare models" through the same `cross_val` folds; a dense-layer network builder with a live training curve and early stopping; save a model and generate a predict-on-new-CSV script). Every click is one readable Qu script the panel runs and draws; the old ML templates stay under an Examples menu.

- Boundary value problems: new `bvp(f, bc, x, y0)` (two-point problems `y' = f(x, y)` by fourth-order collocation, the scheme of SciPy's `solve_bvp` and MATLAB's `bvp4c`: damped Newton, residual-driven mesh refinement; the record carries `status` of `"converged"`, `"max_nodes"`, `"singular"` or `"no_convergence"` rather than failing) and `bvp_eval(sol, xq)` to evaluate the solution anywhere with the cubic Hermite interpolant.

- Method of lines: new `sparse.diffmat(n, [h], [order], [bc])` (central first/second derivative as a sparse matrix; one-sided second-order ends, periodic or Dirichlet), `sparse.laplacian(shape, [h], [bc])` (1-D and 2-D discrete negative Laplacian, Dirichlet, Neumann or periodic; 2-D node `(i, j)` is unknown `i + nx*j`) and `chebdiff(n)` (Chebyshev differentiation matrix and nodes, returns `{D, x}`), so a PDE is a one-line right-hand side for `ode_stiff` or a system for `sparse.solve`.

- Integration and optimisation: new `integral2(f, xa, xb, ya, yb)` (adaptive double integral, nested `quad`; `ya`/`yb` may be functions of `x` for non-rectangular regions, limits may be infinite, `max_evals` bounds the work) and `fminbnd(f, a, b)` (Brent's bounded scalar minimisation, returns `{params, value, converged, iterations}`).

- Matrix functions: new `schur(A)` (real Schur form, returns `{T, U}` with `A = U*T*U'`), `sqrtm(A)` and `logm(A)` (principal root and logarithm through the complex Schur form; real unless `A` has a negative real eigenvalue, in which case the complex principal value is returned; a nilpotent `sqrtm` or singular `logm` is an error), and `sylvester(A, B, C)` / `lyap(A, Q)` (Bartels-Stewart; an equation with no unique solution is an error).

- Special functions: new `erfinv`, `erfcinv`, `gammainc(x, a, ["lower"|"upper"])`, `betainc(x, a, b)`, `beta(a, b)`, `besselj`/`bessely`/`besseli`/`besselk(nu, x)` (real order, real argument, about 1e-12 or better against mpmath and scipy), `expint(x)` (E1), `ellipke(m)` (returns `{K, E}`), `legendre(n, x)` (associated Legendre `P_n^m` for `m = 0..n`, MATLAB's convention) and `zeta(s)` (real `s`; `zeta(1)` is an error). They work elementwise like `gamma` and `erf`; out-of-domain elements give `NaN`.

- Solvers: new `fsolve(f, x0)` (nonlinear systems by damped Newton with a Levenberg-Marquardt fallback; non-square systems are least squares; failure is `converged=false`, not an error), `linprog(c, A, b, ...)` (two-phase simplex with Bland's rule against cycling; `status` is `"optimal"`, `"infeasible"` or `"unbounded"`; bounds default to `-Inf..Inf`, so pass `lb=0` for the standard form) and `quadprog(H, f, ...)` (convex QP: exact infeasible/unbounded classification, interior point, then an exact active-set polish; an indefinite or asymmetric `H` is an error). `minimize` gains `method="nelder_mead"` (derivative-free simplex); `method="bfgs"` is the unchanged default.

- Sparse: new `sparse.cg`, `sparse.gmres` and `sparse.bicgstab` iterative solvers with a starting guess `x0`, `tol`, `max_iter`, `precond="jacobi"` and a result record (`x`, `iterations`, `residual`, `converged`, `status`).

- `eig` no longer fails on permutation-like matrices such as the companion matrix of `x^4 + 1` ("Schur (QR iteration did not converge)"). When the plain double-shift iteration stalls, it now falls back to the windowed solver, which has exceptional shifts. Checked on the companion matrices of `x^n + c` for n = 3 to 12.

- Polynomials: new `roots(p)` (companion-matrix eigenvalues, each answer verified against the polynomial and recomputed by an Aberth iteration if the eigenvalue solver fails or is inaccurate), `poly(r)` (coefficients from roots, real when the roots come in conjugate pairs), `deconv(b, a)` (long division, returns `{q, r}`), `polyder(p)` and `polyint(p, [k])`. Highest power first, like `polyfit`, `polyval` and `conv`.

- Number theory: new `gcd`, `lcm`, `primes(n)`, `isprime`, `factor(n)`, `nchoosek(n, k)` and `factorial`. They take integers only and say so for anything else; results that `f64` cannot hold exactly (above 2^53) are errors rather than rounded values. `gcd`/`lcm`/`isprime`/`factorial` also work elementwise on vectors.

- Matrix builders and subspaces: new `toeplitz(c, [r])`, `hankel(c, [r])`, `vander(v, [n])`, `null(A)` and `orth(A)` (orthonormal bases from the SVD, MATLAB's rank tolerance), and `gradient(v, [h])` (central differences inside, one-sided at the ends, uniform spacing or a coordinate vector).

- Qu Studio has a Loop tab for software-in-the-loop and hardware-in-the-loop work: pick a plant and a controller (an example, a `.qu` file, the file in the editor, or for the controller a compiled C library), run it in SIL (as fast as possible, on the virtual clock) or HIL (paced against real time), and watch a live scope with an on-time / running-late readout (steps, overruns, worst and mean lateness). It generates one ordinary Qu script you can copy or open in the editor. A run can be recorded, replayed, and compared against a reference trace with per-signal tolerances and pass/fail; an optional I/O section binds the loop to a serial port or a TCP address (tested against a loopback stand-in, not real hardware).

- `run_for` no longer drops the last tick. Each tick is now computed as `k * interval` instead of adding the interval repeatedly, which let rounding error push the final tick just past the end: `every 50 ms` with `run_for(1)` fired 19 times instead of 20, and 5 s at 1 ms gave 4999 steps instead of 5000. A run that ends strictly before a tick still does not fire it.

- Judging a model: `cross_val(fit, X, y, ...)` runs k-fold cross-validation of anything that fits a model (a function you wrote, or a builder such as `knn_model` passed by name with its extra arguments after `y`) and returns the per-fold scores with their mean and spread; `grid_search(fit, X, y, grid)` does it over every combination of a record of lists on the same folds and reports the best; `roc_curve` and `pr_curve` return the full curves with `auc` and average precision (checked against the textbook values 0.75 and 0.8333).

- ODE events now match SciPy's `solve_ivp`. `ode45`, `ode23` and `ode_stiff` take a list of event functions (`events=("hit", "apex")`), a `direction=` filter (`-1` falling, `1` rising, `0` both) and a `terminal=` that is true/false or a count (`terminal=3` stops at the third occurrence), each as one value for all events or one per event; an entry can also be a record, `{f = "hit", direction = -1, terminal = true}`. With a list, `t_events` and `y_events` hold one entry per event function, and `event_order` and `terminal_event` say what happened in which order and which event stopped the run. A lambda now works as an event function. A step that starts exactly on an event is not an event, so a bouncing ball can be simulated by restarting from each impact; an event value of NaN is now an error instead of a silently missed crossing. One bare function with no new keywords behaves and returns exactly as before.

- New `trace_diff(a, b, [rtol=1e-9], [atol=1e-12])` for back-to-back comparison of two runs: it returns `{ok, max_abs, max_rel, worst_index, first_bad_index, n, n_bad}` instead of raising, for two vectors, two matrices (one signal per column) or two records/tables of named signals (then it also names the worst and the first failing signal). A length mismatch is an error that states both lengths.

- New `trace_save(path, trace)` and `trace_load(path)` record and replay a set of named signals (a record of vectors or a table) as `.csv` or `.npz`. They reuse the existing CSV and NumPy writers; new is that one call takes a record or a table, the output is the same bytes for the same signals, anything that is not a trace is refused, and either format gives back the same record of vectors. Values come back bit for bit (a NaN keeps its payload only in `.npz`).

- `run_for(duration, pace=1)` runs the `every`/`after`/`at` timers against the wall clock instead of only on the virtual timeline: `pace` is the real-time factor, each firing waits for its deadline, and the new `run_for_stats()` then reports `{steps, overruns, max_lateness_ms, mean_lateness_ms, paced, pace, wall_ms, lateness_ms}`, with `tolerance=` (default 1 ms) deciding what counts as an overrun. This is soft real time: it reports lateness, it does not guarantee deadlines. Without `pace=`, `run_for` is unchanged.

- Dependencies: `lopdf` 0.45 to 0.47 (PDF), `calamine` 0.36 to 0.38 and `rust_xlsxwriter` 0.99 to 0.102 (Excel), `zeromq` 0.6 to 0.7 (Jupyter kernel) and the optional `tch` 0.26 to 0.27. Only these crates and the few they newly need were updated in the lockfile; the rest stay where they were, because a newer `candle-core` does not compile on the Rust 1.93 toolchain.

## [0.4.13] - 2026-11-14

- Qu Studio: the "Drop to open" overlay no longer gets stuck on screen. A drag that left the window quickly or was cancelled sent no "leave" event, so the overlay stayed up. It now clears on Esc, on any click, when the pointer moves again, or after 15 seconds, it has a ✕ button, and the drag counter behind it is reset each time.

- `spectrogram` is about 3x faster: on a million samples with a 512-point window it takes about 25 ms instead of 60-100 ms (the STFT itself is 13 ms). The dB values are computed straight from the transform's data instead of one checked lookup, one `hypot` and one copy per element; the result is the same to floating-point rounding.

- New linear time-invariant system objects, with an `lti_` prefix because `tf`, `zpk`, `step` and `simulate` already mean other things. `lti_ss(A, B, C, D, [dt])`, `lti_tf(num, den, [dt])` and `lti_zpk(z, p, k, [dt])` build a system (continuous when `dt` is 0 or omitted, discrete otherwise); it keeps both a state-space realization and the description it was built from. `lti_to_ss`, `lti_to_tf` and `lti_to_zpk` convert; `lti_poles`, `lti_zeros`, `lti_dcgain`, `lti_is_stable` and `lti_freqresp(sys, w)` analyse. Dimension mismatches and improper transfer functions are reported with the offending shape or degree.

- New `lti_step(sys, t)`, `lti_impulse(sys, t)` and `lti_lsim(sys, u, t, [x0])`, each returning `{t, y, x}`. A continuous system is simulated exactly at the sample times for an input that is constant or linear between samples (matrix exponential of an augmented matrix, no ODE solver and no tolerance); a discrete system by its difference equation. A first-order lag's step response matches `1 - exp(-t/tau)` to 2e-15.

- New `lti_series(a, b)`, `lti_parallel(a, b)` and `lti_feedback(plant, [controller], [sign=-1])` connect systems, and `lti_c2d(sys, dt, [method])` (`"zoh"`, `"tustin"`, `"euler"`, `"backward"`) and `lti_d2c(sys, [method])` (`"zoh"`, `"tustin"`) convert between continuous and discrete time.

- New `lti_bode(sys, [w])`, returning `{w, mag_db, phase_deg}` with the phase unwrapped, and `lti_margin(sys)`, returning the gain and phase margins of a loop and the frequencies they are measured at. For `1/(s(s+1)(s+2))` the gain margin is 6 (15.56 dB) at `sqrt(2)` rad/s. A filter model from `butter`, `fir1` and the other designers can be passed to any `lti_` function as a discrete system.

- `filtfilt` now raises an error when the signal is no longer than the padding the filter needs at each end (`3*(2*sections+1)` for an IIR design, `3*taps` for an FIR), as SciPy does. It used to return finite but meaningless numbers for such a signal. The message gives both numbers.

- The VS Code plugin restarts `qu lsp` if it exits unexpectedly (after 1, 2 and 4 seconds, at most three times a minute), instead of leaving hover and completion off until the window is reloaded.

- New `window(name, n, [sym=true])`: the window vector for `"hann"`, `"hamming"`, `"blackman"`, `"kaiser"` (`beta=`), `"rect"`, `"bartlett"`, `"tukey"` (`alpha=`), `"gaussian"` (`std=`), `"blackmanharris"`, `"nuttall"` and `"flattop"`; `sym=false` gives the periodic form. `fir1` and the spectral estimators (`welch`, `periodogram`, `psd`, `csd`, `spectrum`, `spectral_coherence`) accept the same names in `window=`. Existing window names give the same values as before.

- New `remez(order, bands, desired, [weights], [fs])` (also `firpm`): Parks-McClellan equiripple linear-phase FIR design by the Remez exchange algorithm, for even orders (Type I) and odd orders (Type II). The result is a filter model like `fir1`'s and works with `freqz`, `filtfilt`, `fvtool` and `filter_info`. Taps agree with SciPy's `remez` to 1e-6. Antisymmetric designs (Hilbert, differentiator) are reported as not supported.

- New `kaiserord(freqs, amps, dev, [fs])`: Kaiser's estimate of the FIR order and window `beta` for a ripple specification. It returns `{order, beta, wn, kind}` for `fir1(r.order, r.wn, kind=r.kind, window="kaiser", beta=r.beta, fs=fs)`.

- New `buttord`, `cheb1ord`, `cheb2ord` and `ellipord`: `buttord(wp, ws, rp, rs, fs)` returns `{order, wn, kind}`, the lowest filter order that loses at most `rp` dB over the passband and at least `rs` dB over the stopband, with the frequency and band shape to pass to `butter`/`cheby1`/`cheby2`/`ellip`. One edge each is a lowpass or highpass, two each a bandpass or bandstop. Orders and frequencies agree with SciPy; a design at the returned order is checked against its specification with `freqz` for all four families and band shapes.

- Qu Studio: a syntax error caused by an unclosed `(`, `[` or `{` is now marked on the bracket that was never closed. The parser reports it where it finally notices (often the end of the file or a later line), which put the squiggle far from the mistake.

- Qu Studio's Window Functions example skipped the DC bin (`W[1:512]`; Qu slices include both ends), labelled bin numbers as "Normalized Frequency", and a comment in the PSD example said slices were half-open. The example now plots 512 points against a real normalized-frequency axis.

- A check that every built-in Studio template runs and that the plotting ones draw a figure now runs with the engine tests (`qu-cli/tests/studio_templates.rs`), so a broken template fails the build.

- `fvtool` now starts a fresh figure, like `figure()`: whatever was drawn before is kept as its own figure instead of having the 2x2 filter panel merged into it.

- Office files: the `zip` dependency of the OOXML reader is now version 9 (a file entry whose name is not valid UTF-8 is reported as a damaged package entry instead of being used with a lossy name).

## [0.4.12] - 2026-11-12

- New `qu lsp`: a Language Server Protocol server on stdin/stdout, so any editor with an LSP client gets the same Qu intelligence. It serves syntax-error diagnostics on every change, hover (a builtin's signature and summary, or a user function's header), completion (builtins, the file's functions and variables, keywords, module members after `xlsx.`), signature help with the active parameter, the outline (functions, `#%%` cells, `# ---` sections) and go-to-definition within a file. The VS Code extension starts it automatically; `editors/README.md` has the configuration for Neovim, Helix, Sublime LSP, Kate and JetBrains (LSP4IJ), and says which of them were tested (the server and the VS Code extension were, the latter in a VSCodium extension host; the other editors' configurations were not run).

- Qu Studio has a code outline: a sidebar list of the file's functions, `#%%` cells and `# ---` sections (click to jump), and Ctrl+Shift+O / breadcrumbs in the editor. Syntax errors now show as squiggles as you type, and a run that fails puts a marker on the line it failed at.

- Qu Studio: Ctrl+Enter and Alt+Enter did nothing in the editor (they were bound to a key code that does not exist in the bundled Monaco), and Ctrl+Enter ran the buffer as it was when the editor opened. Ctrl+Enter now runs the current buffer, Alt+Enter runs the selection or the current line, and Shift+Enter in a file without `#%%` runs the whole file.

- Qu Studio's built-in templates K-Means, Neural Network and Spectrogram ran with an error or drew no figure, and FFT Analysis skipped the DC bin; all four are fixed and each template now runs cleanly.

- `filtfilt` now pads each end by odd reflection (`3*(order+1)` samples) and starts each pass from its steady state, as SciPy and MATLAB do. A constant input comes back constant; before, `butter(4, "low", 50, 1000)` on all-ones returned 0.551 at the first sample and 0.0004 at the last. Results near the edges of every `filtfilt` call change.

- `sosfilt`, `filtfilt` and `filter_init(filt, x)` now refuse a `Signal` whose `Fs` differs from the rate the filter was designed for, naming both rates. Filters with no `fs` or the normalized `fs = 2` are exempt.

- New filter builtins: `bessel(order, kind, cutoff, fs)`, `notch(f0, q, fs)`, `peak(f0, q, fs)`, `allpass(f0, q, fs)`; `filter_from_sos`, `filter_from_tf`, `filter_from_zpk` to bring coefficients designed elsewhere into a filter model; `tf(filt)` and `zpk(filt)` to read them back; `bode(filt, [n])` accepts a filter model.

- `group_delay` (and `fvtool`'s delay panel, and the delay in `filter_info`) is now exact: it is computed in closed form instead of unwrapping a sampled phase, which aliased whenever the delay was long relative to the number of points (`group_delay(fir1(2000, 0.3))` returned -22 at the default 512 points, the right answer is 1000; `fir1(20, 0.3)` at 9 or 11 points returned values between -6 and 5, the right answer is 10).

- Qu Studio: Run Cell runs only that cell in the session's kernel. It used to re-send every earlier cell, so their prints and plots fired again and `x = x + 1` was applied twice. Terminal lines no longer show a doubled glyph.

- New filter-measurement builtins: `impz(filt, [n])` and `stepz(filt, [n])` (impulse and step response), `step_info(y, [fs])` (rise 10-90 %, settling 2 %, overshoot, peak, tau at 63.2 %, delay), and `filter_info(filt)`, one record with the numbers a filter designer shows beside its plots: passband delay and its spread, impulse length, tau (from the step response and from the slowest pole), -3 dB edges and bandwidth, DC gain, stability margin. The step numbers are measured against the filter's DC gain, so a slow filter is not misread from a truncated response; high-pass and band-pass filters, which have no DC gain, report them as `nan`.

- Filter design now rejects what used to produce a broken filter: `cheby1`/`cheby2` skipped the Nyquist check (`cheby1(4, 1, "low", 600, 1000)` returned an unstable filter), every design accepted a zero, negative, NaN or reversed band edge, and `fir1` with an odd order and `"high"`/`"stop"` returned taps around 1e16. Each is now an error that names the problem.

- Qu Studio's DSP tab has a new Filter Designer: pick the family (Butterworth, Chebyshev I/II, elliptic, FIR), type, order, edges, ripple and attenuation; drag the cutoff on the magnitude plot; see impulse/step, poles and zeros, Nyquist, phase and group delay, and a test signal before and after; a numbers card gives delay, impulse length, tau, rise/settling/overshoot, cutoff and stability margin; the design is shown as Qu code you can copy. A slower older run can no longer overwrite a newer one, and an invalid edit keeps the last good plot instead of blanking it.

- Qu Studio no longer slows down after a run that leaves a large array in the session. The kernel used to send every numeric variable in full after EVERY run (after `big = randn(5000000)` each later run, even `print(1)`, answered with 98 MB of JSON: 1.6 s in the kernel, about 5 s in Studio). A variable with more than 10,000 values now arrives as a preview: its first 2,000 values exactly, min/mean/max over ALL of it, and a bounded profile of ALL of it for the sparkline. In the Variables panel the summary and sparkline cover the whole array, a note says "showing the first 2,000 of N", and **Load all values** fetches the rest on request (up to 2,000,000 per request; CSV export needs the full data). Measured in the built app: the 5M-element run 519 ms, the next trivial run 105 ms (were about 5 s and 5.8 s); the reply is 52 KB. `qu kernel` gains a `{"op":"var","name":...,"start":...,"count":...}` request (a record's field is `name.field`); small variables are sent whole, as before. The one-shot `qu run --emit-data` used by the DSP and Interactive tabs still writes everything.

- Sublime Text: `qu editors install` no longer leaves restored views failing with a modal "Error loading syntax file Packages/Qu/Qu.sublime-syntax: Unable to stat". Older plugin versions (and the installers' file-copy fallback) put the syntax in `Packages/Qu/` or `Packages/User/`; the plugin lives in `Packages/User/Qu/`, and a saved session still names the old path. The install now scans Sublime's saved sessions and writes a hidden alias syntax at each old path that no longer exists, forwarding to the current one (a file already there is never touched; uninstall removes the aliases). The installers' fallback now writes to `Packages/User/Qu` like the CLI does.

- Security (Qu Studio): the window now has a Content-Security-Policy (it had none). Scripts may only load from the app itself; inline and external scripts, outside network connections and outside images are blocked, so a malicious SVG/report or an injection bug cannot run code or phone home with the app's file-system access. Checked in the built app: editor, running scripts, figures, SVG and PDF viewers all work with zero violations. Script-produced report HTML is sanitised (DOMPurify) before it is printed.

- Security (CI): every GitHub Action is pinned to a commit hash (the tag stays in a comment) except `dtolnay/rust-toolchain@stable`, whose toolchain is chosen by the ref name; `ci.yml` runs with a read-only token.

- Security: `pdf.extract_text`, `find_text`, `text_diff`, `to_html` and `replace_text` refuse a page whose content inflates to more than 256 MB (a decompression bomb: a 4 MB PDF made them allocate over 3 GB). They now fail in about 100 ms with a clear error; `QU_PDF_MAX_CONTENT_MB` raises the limit for a genuinely enormous page. Structure-only functions (`page_count`, `info`, `crop_page`, ...) were never affected.

- Security: dependency updates for open advisories: `dompurify` 3.4.17 (critical/high/low, Studio and the UI packages), `vite` 8.3.5, `fast-uri` 3.1.9, `vitest` 5.0.5 (pulls `@vitest/mocker` 5.0.5), `rustls` 0.23.46. `npm audit` reports 0 vulnerabilities for all three packages. Still open: `protobuf` 2.x (only through the optional TensorFlow feature, not in default builds), `glib` and `rand` 0.7 (Tauri 1's Linux GTK stack and a build-time helper; fixed by Tauri 2).

- `pdf.add_annotation(..., type="FreeText", color=[r, g, b])`: `color` is now the TEXT colour (black by default) on a light-yellow callout box. It used to become the annotation's background colour, so `color=[0,0,0]` drew a solid black rectangle over the text.

- VS Code: **Qu: Run File** is now Ctrl+Alt+R (Cmd+Alt+R on macOS), not Ctrl+Alt+Q. On a German keyboard layout AltGr+Q is Ctrl+Alt+Q and types `@`, so typing `@` in a `.qu` file ran the script. (Reload the window after updating the extension; remap in Keyboard Shortcuts if you prefer another key.)

- `pdf.replace_text(src, old, new, page=, count=, case_sensitive=)` changes text in an existing PDF (simple fonts only; composite/CID fonts, Form XObject text and glyphs missing from a subset font are refused with a named error), and `pdf.add_text(src, page, x, y, text, size=, color=, font=)` stamps a line of standard-font text on a page. `pdf.add_annotation` now writes the keys `FreeText` (`/DA`), `Stamp`/`Text` (`/Name`), `Line` (`/L`) and `Ink` (`/InkList`) need to be well-formed.

- New elementwise builtins `atan2(y, x)`, `hypot(x, y)`, `fix(x)` (round toward zero), `rem(a, b)` (remainder with the sign of the dividend, unlike the `mod` operator) and `maximum(a, b)`/`minimum(a, b)` (the names for the elementwise two-argument `max`/`min`). The spec listed `atan2` as guaranteed and it did not exist.

- New `isnan(x)`, `isinf(x)`, `isfinite(x)`: a `bool` for a scalar, a `mask` for a vector so `x[isfinite(x)]` works, a flat column-major `mask` for a matrix.

- New `cumprod(x)`, `nnz(x)`, `repmat(A, m, n)`, `tril(A, k)`/`triu(A, k)`, `kron(A, B)`, `outer(u, v)` and `cross(a, b)` (3-vectors only; any other length is an error).

- New `lstsq(A, b)` (minimum-norm least squares through the SVD, vector or matrix right-hand sides, real or complex) and `expm(A)` (matrix exponential of a real square matrix, scaling-and-squaring with a degree-13 Pade approximant, checked against `scipy.linalg.expm`). `expm1(x)` is unchanged.

- `write_csv` (and `csvify`, `json2csv`-style converters that share it) wrote numbers with six decimals, so `table(a=[1/3, 123456789.123456789])` was saved as `0.333333` and `123456789.123457` with no warning. Floats are now written with the shortest text that reads back bit-identical (`0.5` and `3` print as before; very small/large values use `e` notation; `-0` keeps its sign). Printing in the terminal is unchanged.

- `randi()` with `lo` or `hi` missing is an error ("randi: requires lo and hi") instead of silently defaulting: `randi(10)` used to become `lo=10, hi=1` and return the constant 10 forever.

- `replace(s, old, new, skip=N)` leaves the first `N` occurrences alone, so "replace only the third one" is sayable: `replace("a a a a a", "a", "X", skip=2, count=1)` is `"a a X a a"`; `count=` is also accepted as a keyword (giving it both ways is an error). `skip=` counts the occurrences that would be replaced, after `keep=` and zero-width matches are filtered. Also fixes the regex path, where an empty match consumed one of the `count` slots.

## [0.4.11] - 2026-10-27

Qu Studio shows a script's output while it runs and has a Stop button; scripts run from their own folder; dropping a file onto the Windows window opens it again; PDF `Highlight`/`Underline`/`StrikeOut`/`Squiggly` annotations draw; the quickstart explains `pdf.render`'s PDFium setup.

- Qu Studio runs a script with its own folder as the working directory, so `list_dir("projects")`, `read_csv("data.csv")` or a relative import written next to the script resolve (they used to resolve against whichever folder Studio was started from, which is how a script that works from the command line failed with "could not read `projects`" in Studio). `qu kernel` takes `"cwd"` on a `run` request; Studio sends the folder of the active file, and its path as `"file"` so a trace names the real file.

- Qu Studio on Windows: dropping a file onto the window now goes through the web view's own drop handling (`fileDropEnabled: false` in `tauri.windows.conf.json`). The native handler Tauri 1 installs accepted the drop (the copy cursor showed) and then delivered nothing on current WebView2, so nothing opened. Dropped files open as before (`.qu`, `.svg`, `.pdf`, text); the one difference is that a dropped file has no path on disk, so the first Save asks where to save. Opening a file with the Open button, the file tree or `Qu Studio.exe "path"` is unchanged and keeps the path.

- CI: the Studio smoke-render job is pinned to `ubuntu-24.04` (`ubuntu-latest` is 26.04, where Playwright 1.56 cannot install Chromium).

- Qu Studio shows a script's output while it runs, and has a **Stop** button. The Run button used to hold everything a script printed until the script ended, so a long-running one (a monitor loop, a serial reader) showed only `> Executing...`, and a script that never ended could not be stopped at all (Restart was disabled mid-run and could not reach a running kernel). `qu kernel` now takes `"stream": true` on a `run` request and sends each chunk of output as `{"op":"out","text":...}` as it is produced; Studio forwards them to the terminal (batched, so a script printing thousands of lines a second does not freeze the window; the terminal keeps the newest 5000 lines). Stop ends the interpreter at once (about 60 ms); session variables from earlier runs are cleared, as with Restart. Note `sleep` takes milliseconds.

- `pdf.add_annotation` now draws `Highlight`, `Underline`, `StrikeOut` and `Squiggly`: it writes `/QuadPoints` from `rect=` and a default colour (a `Highlight` used to exist in the file but render as nothing); new optional `color=[r, g, b]` for any type; annotations are flagged printable. Docs: pages are counted from 1 (the signatures said `page_index`), and the quickstart explains that `pdf.render` needs PDFium (`pdfium.dll` / `libpdfium.so` / `libpdfium.dylib` next to `qu`, or `QU_PDFIUM`).

## [0.4.10] - 2026-10-16

Dense `qr`, `svd` and `eig` are 3.7-5x faster at 1000x1000 (within 1.1-1.35x of single-thread NumPy); the interpreter is faster at calls, record reads and in-place variable writes; `dict` is O(n) instead of O(n^2); errors in imported files name the right file; `qu test --timeout`; unterminated strings are parse errors; the Windows installers find editors the way `qu editors` does and show where each was found; editor grammars 0.2.1.

- Both Windows installers (CLI and Studio) detect VS Code, VSCodium, Cursor, Windsurf, Sublime Text and Notepad++ the way `qu editors detect` does -- App Paths under both exe spellings, the Uninstall keys of both registry views, then Program Files/Programs folders -- and show where each was found on the Components page. The old probe read one App Paths spelling, so editors that register only through Uninstall keys (VSCodium, Cursor and Sublime here) showed no location.

- Docs: book rows and function pages for `pack`, `unpack`, `swap_endian` and `crc32` (they had none); regenerated builtin table and index.

- Tests: the `--max-time` and `qu test --timeout` hang scripts do real work per iteration; a bare `x = x + 1` loop now reaches the 10M-iteration safety stop in under a second.

- Dense `qr`, `svd`, `eig` are blocked/faster on large matrices (cutoffs: QR from 144, SVD and symmetric eig from 128, general eig from 32; smaller sizes use the old kernels). The general (non-symmetric) eigenvalue path now stops after a bounded number of Schur iterations instead of looping, and eigenvalue ORDER can differ from earlier versions for some matrices -- sort before comparing. Paired against the old kernels and single-thread NumPy in `docs/perf-0.4.9.md` (1000x1000: qr 4.9x, svd 4.8x, symmetric eig 4.3x, general eig 3.7x faster, within 1.1-1.35x of NumPy; at 100x100 the symmetric/QR/SVD paths are unchanged within noise).

- Errors inside an imported file now name that file: a trace used to print the main script's name with the imported file's line number (`main.qu:5 in wrap()` for line 5 of `helpers.qu`). `Stmt::SourceLine` markers carry a file tag, so every frame of `error_trace`, `e.file`, `e.line` and `e.trace` shows `helpers.qu:5` (the path relative to the main script, or the bundled name in a `qu build` binary).

- `qu test --timeout <secs>` (default 60, 0 = none): every test runs in its own child `qu` process, so a hung test is killed alone and reported `FAILED (timeout)` while the run continues; each test also starts from a fresh interpreter. With `--timeout 0` the in-process interpreter is replaced after an interpreter panic so a panic cannot corrupt the next test.

- Lexer: an unterminated `r"""...`, `r"..."` or ordinary string is now a parse error at the position where it opened (`unterminated raw string starting at line L:C`) instead of silently swallowing the rest of the file. A `r"""` string may now end in `"` (longest match: `r"""say "hi""""`).

- `qu fmt` and `qu test` directory walks skip symlinks and Windows junctions/reparse points and stop at depth 40 (a link cycle looped forever). `qu fmt` now spaces `<` and `>` as comparison operators between two operands (`a>3` becomes `a > 3`), but not in `model<"filter">` / `record<Circle>` type refinements.

- Editor grammars 0.2.1: builtin function names (`read`, `set`, `fit`, `input`, `error`, `warn`, `swap`, `spawn`, `simulate`, `animate`, `circuit`, `compile`, `spectrum`, `param`, `signal`, `table`) are no longer coloured as keywords; the genuine contextual keywords (`after`, `parallel`, `select`, `type`, `where`) are coloured only in position in the VS Code, Sublime and Vim grammars (the Notepad++ UDL cannot anchor a word, so it leaves them plain). `qu editors check` has no warnings.

- Docs: Qu has no closures and a nested function leaks into the global namespace; `docx.add_heading` `level`, `stft` `hop` and `pdf.to_html` `pages` are positional (signature rows corrected); a bool vector comes back from `.npy` as a numeric vector.

- Interpreter overhead (measured in `docs/perf-0.4.9.md`, addendum): user-function calls, record field reads, `length`/`str`/`get`, list append/index, string building, `v[i] = x`, `M[i, j] = x` and dict loops are 1.5-3.5x faster, and calls of straight-line arithmetic helpers up to 10x (1e6 calls of a one-line function 0.97 s to 0.33 s, `rec.x` loop 0.69 s to 0.19 s). Variable writes no longer allocate, builtins late in the dispatch `match` no longer pay for the arms above them, `"k{i}"` interpolations are parsed once. No behaviour change: errors, traces, `e.stack`, aliasing and shadowing are pinned by `tests/interp_overhead.rs`. Not done: slot-resolved frames (bounded at ~15%).

- `dict` is fast at any size: `get` uses a hash index (built once a dict has more than 16 entries) and `d = set(d, k, v)` updates a dict nobody else holds in place instead of copying every key and value, so n inserts are O(n), not O(n^2): 100,000 inserts took over two minutes and did not finish, now 0.18 s, and 100,000 lookups take 0.21 s. `dict(keys, values)` is linear too. Behaviour is unchanged: key order, number-key normalisation, "first position, last value" for repeated keys, and an alias of the dict never sees the update (`e = d; d = set(d, ...)` leaves `e` alone); a script that defines its own `set` is not bypassed.

- `qu.exe` and `qu-jupyter.exe` now carry Windows version information (product, company, description, file version), an icon and a manifest (they had none, which makes antivirus engines more suspicious of an unsigned program); Qu Studio's copyright field is filled in. Releases also get GitHub build-provenance attestations, a Sigstore-signed `SHA256SUMS`, and `SHA256SUMS-studio-<platform>` for the Studio installers (each step is optional: a failure never blocks a release). New docs/code-signing.md: how to verify a download, the code-signing policy, and what is needed from the project owner to obtain a signing certificate.

## [0.4.9] - 2026-10-07

Qu Studio opens `.qu`, `.svg` and `.pdf` files by double-click, by path and by drag and drop; `.qu` is a registered file type on Windows, Linux and macOS; `qu editors` detects and installs the plugins for VS Code, VSCodium, Cursor, Windsurf, Notepad++, Sublime Text, Vim/Neovim and the Jupyter kernel; `sci`, `sprintf`, `printf`, `diff_lines`; much faster `inv`/`solve`/`lu`, `sort` and function calls; and plots of very small values no longer collapse.


- `.qu` files open the standard way: the Windows installers register a "Qu script" file type per user (Studio: double-click opens in Qu Studio, *Edit with Qu Studio*, listed under *Open with*; CLI: double-click opens in an editor, a separate *Run with Qu* right-click verb runs it, never on double-click). An existing `.qu` owner is never taken over and uninstall removes only what was written; `/NOASSOC` skips it. The `.deb`/`.rpm` ship a shared-mime-info definition (`application/x-qu-script`) and a desktop entry with `MimeType=` and `%F`; macOS gets `CFBundleDocumentTypes`/UTI `com.qu.script`. The Windows installers also offer VSCodium, Cursor and Windsurf plugins and install editor plugins through `qu editors install` when available. New "Opening .qu files" section in the quickstart.

- Qu Studio: opens files by path and by drag and drop. `Qu Studio.exe "<path>"` (a `.qu`, `.svg` or `.pdf`, spaces and unicode fine, `\\?\` prefixes stripped) opens that file at startup (`get_startup_file` command plus a `qu-open-file` event fallback; one window per launch, no single-instance hand-off; macOS `RunEvent::Opened` does not exist in Tauri 1.8). Dropping files shows a "Drop to open" target; unsupported types are refused with a message naming the file. New SVG viewer (DOMPurify-sanitised, wheel/drag pan-zoom, Fit, 100%, View source) and PDF viewer (native web-view PDF, else an "Open in system viewer" fallback); 200 MB cap. Ctrl+O now uses the native dialog so opened files keep their path. Also: the status bar's `Ln, Col` now follows the caret (it was stuck at 1, 1), long tab names truncate with a tooltip, the top bar and panels fit at the 800 px minimum width (the Run button used to fall off the edge), and animations honour `prefers-reduced-motion`.

- New `qu editors detect|status|install|uninstall|check`: makes "the editor plugins are installed and running" checkable and fixable from the `qu` binary (all plugin files are embedded). Covers VS Code, VSCodium, Cursor, Windsurf, Notepad++, Sublime Text 3/4, Vim, Neovim and the Jupyter kernel. `detect` finds editors through the Windows registry (`App Paths`, `Uninstall`), `PATH`, known folders, macOS `.app` bundles, Linux paths and Flatpak, records which method found each, honours portable layouts (`data/`, `doLocalConf.xml`, `Data/`), and `qu editors detect <editor>` exits 0/1. `install` (default `--editor auto`) never overwrites an edited file without a `.bak`, updates VS Code's `extensions.json`, replaces a hand-copied `qu-language-0.1.0`, supports `--dry-run` and `--root`; `uninstall` removes only what install wrote; `check` validates every embedded file, compares the grammars' keyword and unit lists with the lexer, and runs a sample through the real engine. The Jupyter kernelspec is health-checked (argv[0] exists and is executable, `{connection_file}` present, the kernel fails fast on a missing connection file).

- Editor plugins 0.2.0: raw strings `r"..."`/`r"""..."""`, `#%%` cell markers, `5mV` unit literals, `A'` no longer starts a string; Notepad++ was missing the `none` constant; the VS Code indent rule said `elif` (the keyword is `elseif`); `qu.executablePath` (default `qu`) with a one-time actionable message instead of an error per keystroke; runtime-error traces (`at file.qu:LINE in f()`) appear in the Problems panel; new Vim/Neovim plugin (`editors/vim-qu`).

- Scientific notation and printf: `sci(x, [digits=3], [style=])` writes `1.23 × 10⁻⁴⁵` (or `style="tex"`: `1.23 \times 10^{-45}`), `"{x:.2sci}"` / `"{x:.2tex}"` do the same inside strings, `{x:.3e}` is now C-style (`1.235e+05`, was `1.235e5`) with `E` added, and `sprintf` / `printf` are new (`%d %i %u %f %e %E %g %G %s %c %x %X %o %%`, flags, width, precision, `*`, C length modifiers, MATLAB-style recycling over vector arguments).

- Plots: a figure whose data all lives below 1e-15 (a rate of 1e-45, a capacitance of 1e-20 F) is no longer treated as flat data: it used to collapse to a line on an axis padded to -1..1. The flat-data test is now relative to the data's size; heatmap and bubble-size scaling got the same fix.

- New `diff_lines(a, b, [changed_only=])`: a line diff of two lists of strings (or two strings), returning records `{op, old, new, text}` with 1-based line numbers (it was missing: `diff` is numeric only and `pdf.text_diff` is PDF only).

- `exec`: the documentation now lists `env=` and `timeout=` (both already worked); a timed-out `exec` no longer lets `taskkill`/`kill` print their own output onto the console.

- Performance (measured in `docs/perf-0.4.9.md`, benchmarks in `benchmarks/perf-0.4.9/`): `inv` is now a blocked LU inverse when the matrix is clearly nonsingular (1000x1000: 1.25 s to 0.09 s; singular and borderline matrices still go through the SVD route and report exactly as before); `lu`, `det` and `solve` use a blocked LU on the SIMD matmul kernel (1000x1000: 2-2.4x faster); calling a user function no longer deep-copies the function's AST on every call (1.4x for a one-line function, 2x for a ~15-statement one, `quad` callbacks 4x); `sort`/`unique` of 65536+ values sort in parallel (1e7: 3-5x, results bit-identical); `filter_ba` with long coefficient vectors is about 2x faster (bit-identical); `M[i, j] = x` is about 1.4x faster; `read_npy` of float64 files is about 2.4x faster. Paired before/after numbers in `docs/perf-0.4.9.md`. Not fixed: `dict` is an association list (lookups and `set` are O(n)), sparse LU is ~6x slower than SuperLU, user-function calls are still ~0.5 us.

## [0.4.8] - 2026-10-06

From Ahmed's feedback file and two internal audits: list element assignment, `extend`, `for` over a table, `r"""..."""` raw strings, error locations in Qu Studio and the kernel (`e.file`, `e.trace`), `qu run --dry-run` and `--watch`, a **security fix making `--sandbox` deny file writes**, and hardening of the file-format readers.

- Fixed from the audits: `parse_json` of an array of objects no longer flattens nested arrays or objects to text (it returns a list of records unless every column is plain numbers or plain strings); the `g` number format follows C's significant-digit rules (`{x:.3g}` of 1.2345e-5 is `1.23e-05`); a list-assignment index error uses the same 0-based wording as reads; a syntax error in `qu run` is labelled a parse error and names the file; `--dry-run` names the path it skips, not the document handle.

- Qu Studio's terminal and the Jupyter kernel now show where a runtime error happened: the `qu kernel` run reply carries `at file:LINE in f()` / `called from ...` lines under the message (an optional `file` field in the request names the script), and Studio prints each on its own terminal line.

- **Security fix: `qu run --sandbox` now really denies file-writing calls.** It denied network, processes and a few file calls but let `write_text`, `append_text`, `write_all`, `save*`, `savefig`, `write_report`, `make_file`, `mkdir`, `write_array`, `bytes_write` and the rest through (found by an internal audit). One shared list (`is_file_writer`) now backs both `--sandbox` and `--dry-run`; `--dry-run` also refuses `fopen` in a write mode, since a file handle cannot be faked.

- `qu run --watch` is only a flag before a bare `--`, ignores the moment an editor's atomic save removes the file, and both `--watch` and `--dry-run` are listed in `qu --help`.

- Dependency security updates from Dependabot (dompurify 3.4.16, rustls 0.23.45, vitest 5 with vite 6.4, source-map-js 1.2.2, tokenizers 0.23, uuid 1.27, ...). `qu-ui-components/react` moved to vite ^6.4.3 so vitest 5 installs. The tailwindcss 3 -> 4 and vite 8 bumps are deliberately not applied.

- Hardening of the NumPy/HDF5/zip/PDF readers against memory and CPU amplification from malformed files (caps on decoded strings, B-tree and continuation walks, total decompressed size).

- From Ahmed's feedback file: `xs[i] = v` assigns a list element; `extend(list, other)` concatenates lists (`append` nests); `for row in table` iterates rows as records (so `for o in parse_json(...)` works on a JSON array of objects); `r"""..."""` is a raw string that can contain quotes and braces; `e.file` and `e.trace` in a `catch`; `qu run --watch` re-runs on save; `qu run --dry-run` skips file-writing calls; `--max-time` runs now stream output unbuffered so the last lines survive the kill.

## [0.4.7] - 2026-10-06

New: numerical integration and ODE solvers (`trapz`, `cumtrapz`, `simpson`, `quad`, `ode45`, `ode23`, `ode_stiff`, `rk4`), `import sparse`, NumPy and HDF5 readers, `qu test` and `qu fmt`, runtime errors with file:line and call chain, `pdf.images`/`extract_image`/`to_html`, and the second Office wave (xlsx sheet operations, pptx charts and shapes, docx editing).


- New `qu test [paths] [--filter s] [--fail-fast] [--json]`: runs every top-level zero-argument `test_*` function (a fresh interpreter per file; a file with none runs as a script), prints PASS/FAIL with file:line, error location and time, exits 1 on failure and 2 if nothing was found. New `qu fmt [paths] [--check] [--stdin]`: a conservative lexer-driven formatter (block indentation, trailing whitespace, final newline, spacing after commas and around `== != <= >=` and the compound-assignment operators (`<` and `>` are left alone)); comments and string contents are untouched and the result is idempotent and token-for-token identical.

- `import sparse`: compressed-sparse-row matrices as immutable values (zero-based indices). `from_triplets` (duplicates summed), `from_dense`, `eye`, `diag`, `random(m, n, density, seed=)`, `size`/`nnz`/`density`/`get`/`triplets`/`to_dense`/`transpose`, `add`/`sub`/`scale`/`hadamard`/`mul` (sparse, vector or dense right-hand side) and `solve` with sparse LU (Gilbert-Peierls, partial pivoting, reverse Cuthill-McKee ordering -- not COLAMD), conjugate gradient (optional Jacobi) and BiCGSTAB, the iterative ones returning `x`, `iterations`, `residual`, `converged`, `status`. Sizes are capped (10M rows/cols, 20M entries). `eigs` is not included. *Added in v0.4.7.*

- Scientific binary-format interop. New `read_npy`/`write_npy`/`read_npz`/`write_npz` (NumPy format versions 1-3, either byte order, C or Fortran order, float16/32/64, all int/uint widths, bool, complex64/128; 0-d to 2-d arrays, N-d is an error naming the shape; pickled object arrays are refused and never unpickled; `write_npy` is bit-exact for NaN/inf/-0.0) and a pure-Rust read-only HDF5 reader behind `h5read(path, dataset)` and `h5info(path)` (superblock v0-v3, old-style and link-message groups, contiguous/compact/chunked storage with deflate, shuffle and fletcher32, fixed-point/float/enum/string types). No C library is needed. Anything unsupported -- compound types, other filters, dense link storage, external links -- fails with an error that names it, and every offset, length and allocation read from these untrusted files is bounds-checked and capped. `read_mat` now also reads MATLAB v7.3 files (numeric/logical arrays, char rows, scalar structs) through the HDF5 reader instead of refusing them. Verified against hand-built fixtures written from the format specifications, not yet against files produced by NumPy/h5py/libhdf5.

- Numerical integration and ODEs, new flat builtins (documented in *Signal Processing & Filters*, "Numerical Integration & ODEs"): `trapz`, `cumtrapz`, `simpson` on sampled data (matrix columns integrate along dimension 1); `quad` / `quad_info` (adaptive Gauss-Kronrod G7K15, infinite limits, endpoint singularities; `quad` errors rather than return an unconverged value, `quad_info` returns `{value, error, nfev, intervals, status}`); `ode45` (Dormand-Prince with dense output for `t_eval=`), `ode23` (Bogacki-Shampine), `ode_stiff` (Rosenbrock 2(3) with a numerical Jacobian) and `rk4`, each returning a record `{t, y, steps, nfev, status}` with `y` one row per time point; `events=`/`terminal=` zero-crossing detection on the adaptive solvers. Limits: `ode_stiff` has no `jac=`, events detect one crossing per step and have no `direction=`, `rk4` has no events.

- Runtime errors now say where: `qu run` prints `at file.qu:LINE in function()` and each `called from` line up to the top level under the error message (the `try`/`catch` exception record is unchanged). Line numbers inside an imported module are that module's, shown with the main script's name.

- Hardening from an independent review: `pdf.extract_image` caps an Indexed palette at 255 entries, validates `/BitsPerComponent` and no longer reserves memory from an unchecked `/Width x /Height`; `pdf.to_html` escapes `"` in image names; `docx.split_cell(cols=)` on a table with fewer grid columns than its rows use is an error instead of a panic.

- Friendlier errors and `get` default (from Ahmed's feedback file): using `pdf.x(..)` without `import pdf` says to import it; a reserved word used as a name says it is reserved and lists the keywords; appending a string to a number vector (`o = []`) points at `lines("")`; `get(d, key, default)` now returns `default` for an absent key instead of ignoring the argument.

- `import pdf` reads more of a PDF. `pdf.extract_text` gains `normalize=true` (ligatures expanded, whitespace collapsed, line-end hyphenation re-joined) and `lines=true` (a `List` of lines rebuilt from glyph positions instead of one `Str`; errors rather than guessing when a page's lines cannot be recovered). New `pdf.images` (lists embedded images), `pdf.extract_image` (JPEG and raw/Flate images to an `Image`; JBIG2, CCITT and JPX are refused by name) and `pdf.to_html` (page sections with paragraphs, optional inline images). Layout and fonts are not reproduced, and defaults of the existing call are unchanged. `pdf.render` already gives a page as an `Image`.

- `import xlsx` gains `copy_sheet`, `hide_sheet`, `clear`, `move_range`, `sort_range`, `autofilter`, `create_table`, `add_comment` and `add_image` (PNG/JPEG/GIF). Charts saved earlier survive every operation. Formulas pointing into moved cells are not rewritten; `autofilter` only switches filtering on.

- `import pptx` gains `add_chart` (scatter/line/bar/barh), `add_nyquist_chart` (equal axes, square grid), `add_shape`, `rotate_shape` and `align_shapes`. Chart data is cached literals, not an embedded workbook; use `xlsx.add_chart` for an editable chart. `delete_shape` now removes a chart part when its frame was the last reference, and `duplicate_slide` gives the copy its own chart part.

- `import docx` edits what a document already says: tables (`add_row`, `add_column`, `merge_cells`, `split_cell`), character formatting of a matched span of text (`format_text` -- runs are cut at the span's edges, inside links and tracked insertions too), `line_spacing`, `move_paragraph`, footnote creation (`add_footnote`, which builds the footnotes part and note styles when the document has none) and tracked changes (`track_insert`, `track_delete`, written as `w:ins`/`w:del` with author and date; `accept_changes` now also removes a paragraph whose mark was tracked-deleted). Fixed on the way: cutting a run in two (`add_link`/`add_comment` on part of a run) gave its right half a second `w:rPr`, which Word rejects.

## [0.4.6] - 2026-10-01

**Changed: `rgb()` channels are 0..255 unless the call says otherwise.**
0.4.5 guessed 0..1 fractions when every channel was in 0..1 and one was
not whole; that guess is gone. `rgb(0.5, 0.75, 1.0)` is bytes again
(#010101); write `rgb(0.5, 0.75, 1.0, scale=1)` -- or `scale="normalized"`
-- for fractions. A bare vector `color = [r, g, b]` is 0..255 too.

Installers: both Windows setups (command line and Qu Studio) have a
Components page -- **Jupyter kernel** (on: `qu-jupyter.exe`, registered as
the "Qu" kernel for JupyterLab/Notebook/VS Code, unregistered on
uninstall), **offline documentation** (off: the site in `docs\`, which
`help(name)` then points at), **editor plugins** (VS Code, Sublime Text,
Notepad++, each preselected only when that editor is installed; now
removable on uninstall), and shortcuts: **Qu CLI (REPL)**, **Start
Jupyter (Qu)** (says how to get Jupyter if it is missing) and **Qu
Documentation** in the Start menu, optionally on the desktop. Silent
switches `/WITHDOCS /NOJUPYTER /NOPLUGINS /NOSHORTCUTS /DESKTOP`. Adding
`qu` to the PATH is a component too (on; untick it, or `/NOPATH`). The
release archives now carry `qu-jupyter`, `docs/` and `editors/` too.

Fixed: the Qu Studio installer never actually put `qu` on the PATH (its
in-process registry edit silently did nothing, 0.4.4 and 0.4.5 included).
It now uses the same `path-helper.ps1` as the command-line installer.

Fixed in Qu Studio: the **Interactive** tab opened to a black window (0.4.5):
`react-plotly.js` is CommonJS, and under Vite 8 its default import was the
module object, which crashed React. The CI smoke test now opens every
top-level tab. The editor coloured everything after a transpose (`X_b' *
errors`) as a string, to the end of the file: a `'` right after a name,
number or closing bracket is now highlighted as the operator it is.

Qu Studio's terminal has a **`qu>` prompt**: after Run, keep going in the
same session -- the script's variables are there (Enter runs, Shift+Enter
adds a line, Up/Down recall). A **REPL** setting in the terminal header
chooses one **shared** session for the whole window (as before) or one
session **per file**; in per-file mode the Variables and Figures panels
follow the active file, and closing a file ends its session. The Variables
panel hides the built-in constants (`pi`, `e`, `inf`, `QuCr`, `QuTab`, ...)
behind a toggle unless reassigned (`--emit-vars` and the kernel mark them
`"system": true`); plotting a variable from it no longer blanks the window
(the same `react-plotly.js` import as the Interactive tab). Opening a figure
zooms it out of its thumbnail.
`qu-jupyter install --system` and `qu-jupyter uninstall` are new.

## [0.4.5] - 2026-10-01

**Fixed: Qu Studio 0.4.4 opened to a blank dark window.** Two copies of
React ended up in the bundle (the shared UI components resolved their own
React after the Vite 8 upgrade), which crashes React as the app mounts.
Studio's build now dedupes React, and CI and the release workflow render
the built frontend in a headless browser and fail unless the app mounts.
The status bar shows the real version instead of a fixed "v0.1.0".

The command line: `qu script.qu [args]` runs the script (as `qu run`);
options may come before the command (`qu --live repl x.qu`, `qu --sandbox
x.qu`); `qu repl x.qu` streams the script's output -- and every line typed
at the prompt -- as it is printed instead of after it finishes. `help(name)`
links to the published reference and the catalog on GitHub instead of
repository paths an installed `qu` does not have.

Colours: `rgb(0.5, 0.75, 1.0)` reads MATLAB-style fractions (it rounded to
near-black #010101), `scale=1`/`scale=255` says which outright, and a bare
vector `color = [0.5, 0.75, 1.0]` is a colour -- it reached the SVG verbatim
and drew black. A non-colour value for `color=` is an error that says what
is accepted.

**Changed: `remove_file`/`remove_dir` send to the Recycle Bin/Trash by
default.** A deleted file can be recovered unless the call says
`permanent=true` (the old `recycle_bin=false` still means permanent;
contradicting the two is an error). Where no trash is available, the call
fails naming `permanent=true` instead of deleting for good.

File history: `file_versioning(true)` (or `QU_FILE_HISTORY=1`) keeps the
current content of every file a builtin is about to overwrite --
`write_text`, `write_csv`, `save`, `savefig`, `fopen("w"/"a")`, Office
`save_as`, overwriting copies/moves, permanent deletes and more -- in a
`.qu-versions/` folder beside it, the same store Qu Studio's editor
already keeps, so either sees the other's versions. `file_history(path)`
lists them, `read_version(path, v)` reads one, `restore_version(path, v)`
puts one back (undoably). 50 versions per file; files over 100 MB are not
copied.

`text(x, y, s, rotate=, align=)`: a label tilted (degrees, anticlockwise)
and anchored exactly at its point by the given edge -- gene names at 45
degrees over their arrows, labels at computed positions. `d[key]` reads a
dict (a missing key is an error listing the keys; `get` stays the
forgiving form). Named y ticks (`yticklabels`) widen the left margin
instead of running off the canvas. New catalog example
`qu_genome_synteny.qu`: a gggenomes-style synteny map (gene arrows,
homology ribbons with inversions, a transposon with its GC content) in
about 100 lines of plain Qu.

- **Windows installer for the `qu` command line.** Releases now carry `qu-<version>-windows-x86_64-setup.exe` and `-arm64-setup.exe` next to the zips: a per-user install (no admin prompt) to `%LOCALAPPDATA%\Programs\Qu` that adds `qu` to the user `PATH` without rewriting the rest of it (long PATHs, `%VARS%` and `REG_EXPAND_SZ` kept as they were, no duplicate entry), with `/S`, `/D=<dir>` and a machine-wide `/ALLUSERS`; the uninstaller removes only its own files and `PATH` entry. End-to-end checks live in the manually dispatched `installer-verify-cli.yml` (it edits the registry, so it runs only on a throwaway CI runner).

`import pptx` edits inside slides: speaker notes can now be written
(`set_notes`, creating the notes page -- and a notes master if the deck has
none -- for a slide that has no notes), shapes can be listed with their
kind, position and text (`shapes`) and edited (`set_shape_text`,
`set_slide_title`, `move_shape`, `resize_shape`, `delete_shape`,
`bring_to_front`, `send_to_back`), text runs can carry hyperlinks
(`set_link`, `links`), and the theme's colour and font schemes can be read
and set (`theme_colors`, `theme_fonts`, `set_theme_colors`,
`set_theme_fonts`). Each edit rewrites only the parts it touches.

- `import docx` edits document structure: hyperlinks (`add_link`, `links`), comment creation (`add_comment`), bookmarks and cross-references (`add_bookmark`, `bookmarks`, `add_cross_ref`), fields (`add_field`, `fields`, `add_toc` -- a dirty TOC field Word builds on open; no invented entries), headers/footers per section with `#page`/`#pages` fields (`set_header`, `set_footer`, `header_text`, `footer_text`), page setup and sections (`sections`, `page_setup`, `add_section_break`), and bulleted/numbered lists (`add_list_item`, `set_list`) -- each creating the styles/settings/numbering/comments/header part when the document has none, and leaving every other part byte for byte.

- **xlsx: charts, conditional formatting, data validation.** `xlsx.add_chart` (scatter/line/bar/barh from cell ranges, titles, axis titles and limits, log axes, placement and size), `xlsx.add_nyquist_chart` (Z' vs -Z'' with equal axis scaling for impedance spectroscopy), `xlsx.conditional_format` (comparisons, between, text contains), `xlsx.color_scale`, `xlsx.add_validation` (lists from values or cells, whole/decimal ranges, custom formulas, prompt and error messages). Written into the saved package part by part (the DrawingML chart writer lives in `qu-ooxml` for reuse); a workbook whose cells were not edited now keeps every untouched part byte for byte, and one opened and saved with no edit at all is written back unchanged.

- **Qu Studio's Windows setup (`_x64-setup.exe`) now puts `qu` on your PATH.** It adds its install folder, where the bundled `qu.exe` lives, to the current user's `PATH` (never duplicated, long PATHs preserved intact), and the uninstaller removes exactly that entry; it also copies the VS Code / Sublime Text / Notepad++ syntax integrations when that editor's settings folder exists. Previously no Studio package touched PATH -- the script meant to do it was written for Tauri 2 hooks and never ran. The Studio `.msi`, `.dmg`, `.AppImage`, `.deb` and `.rpm` still do not put `qu` on PATH. The download page no longer lists a macOS Intel command-line build, which the release matrix stopped producing on 2026-09-18.

## [0.4.4] - 2026-09-29

Every family on the distribution-relationships chart, under MATLAB's names:
continuous and discrete uniform, Bernoulli, binomial, geometric, negative
binomial, Poisson, hypergeometric, normal, log-normal, exponential,
Weibull, gamma, beta, chi-square, Student t and F, each with `*pdf`
(mass for the discrete ones), `*cdf`, `*inv`, `*rnd` and `*stat`
(`.mean`/`.var`), and maximum-likelihood `*fit` for twelve of them
(`.params`, `.loglik`; `normfit`, `lognfit`, `expfit`, `gamfit`,
`wblfit`, `betafit`, `unifit`, `poissfit`, `binofit`, `geofit`,
`nbinfit`, `bernfit`) -- 76 new builtins. Discrete masses use Loader's
saddle-point algorithm (as R/SciPy), full precision where a difference of
`lgamma`s loses 12 digits; discrete samplers invert the CDF exactly
(table-driven for wide distributions: a million binomial(1e6, 0.3) draws
in 33 ms). Checked against SciPy and mpmath: worst error a few ulp.

Parameter uncertainty on every least-squares fit (`curve_fit`,
`least_squares`, `circuit_fit`/`sysid`): `stderr`, `cov`, `correlation`,
`t`, `p_values` (Student t on `dof = n - p`), `ci` at `level=`, `rmse`,
`sigma`, and a `note` for zero degrees of freedom or unidentifiable
parameters. `bootstrap=N` (with `seed=`) adds residual-resampling
`bootstrap_stderr`/`bootstrap_ci`. `method=` selects `"lm"` (default),
`"gauss_newton"` or `"gradient_descent"`. `summary(fit)` prints the
parameter table. `least_squares` flags parameters pinned on a bound in
`at_bound`.

Accuracy and performance audit (docs/perf-audit-2026-09-28.md):
`sum`, `mean`, `dot`, `cumsum` and tensor sum/mean use compensated
(Neumaier) summation; `mean` no longer overflows on large finite values;
`norm` no longer overflows/underflows; `var`/`std` use a corrected
two-pass on the compensated mean. `median`/`quantile` use selection
instead of a full sort (5-11x faster, identical results), which also
speeds up `table_describe`. `s = s + "..."` string building appends in
place when the terms provably run no user code (linear instead of
quadratic). Leak probes (streamed printing, Office handles, repeated
fits, general values) show flat memory.

`sleep` takes a duration in any time unit -- `sleep(2 s)`, `sleep(250
ms)`, `sleep(10 us)` -- and a bare number stays milliseconds, as it
always was in the engine (the reference had wrongly documented seconds;
the one book example that followed it, `sleep(0.3)`, now reads `sleep(300
ms)`). A non-time unit is an error, and sub-millisecond durations are no
longer truncated to whole milliseconds.

Release notes on GitHub now carry the changelog since the previous
release instead of the whole file.

Boolean masks read as 0/1 in numeric reductions and arithmetic, as in
MATLAB and NumPy: `sum(x <= c)` counts, `mean(x <= c)` is the fraction
(an empirical CDF), `cumsum`/`prod` accept masks, `(x > 0) * 2` is
numeric, and `any(mask)`/`all(mask)` take a bare mask. Indexing with a
mask is unchanged.

Dependencies: ureq 3, zip 8, calamine 0.36, rust_xlsxwriter 0.99, wgpu
30, nalgebra 0.35, thiserror 2, libloading 0.9, hmac 0.13 / sha2 0.11,
tokenizers 0.22, hdf5-metno 0.15 (`http_get`, `qu-gpu` and Qu Studio's
hosted-LLM client ported). `hf-hub` is gone: 1.0 is async-only, so
`llm_load` now downloads model files itself (streamed through a `.part`
file, so an interrupted download is never mistaken for a cached one),
reads models an earlier version already cached,
and honours `HF_HOME`/`HF_HUB_CACHE`/`HF_TOKEN`; the musl OpenSSL
workaround it needed is gone with it. Frontends: vite 8 (the npm audit
is clean in both packages), fast-uri 3.1.8.

## [0.4.3] - 2026-09-28

Office toolkit (docs/design/toolkit-office.md): `import docx`, `import
pptx`, and in-place workbook editing in `import xlsx`. Documents are
handles (`open`/`new` ... `save_as`), and editing is surgical -- only the
parts an operation touches are rewritten, everything else in the package
(themes, fonts, embedded objects, macros, custom XML) is kept byte for
byte. Word: text, paragraphs, headings, find/replace across runs and
every story part, headings/paragraphs/tables/images/page breaks, cells,
comments, footnotes, tracked-change accept/reject, `to_markdown`,
`to_latex` (figures extracted). PowerPoint: slide text/titles/notes,
replace, add slides from layouts, delete/move/duplicate/hide, text boxes,
images and tables at mm positions. Excel: cells, formulas with
fill-down reference shifting, ranges, sheets, rows/columns, formats,
merge, freeze panes, defined names. `to_pdf` for all three through
LibreOffice when installed. New crates `qu-ooxml` (shared package layer),
`qu-docx`, `qu-pptx`; `qu-xlsx` gains `umya-spreadsheet`. Function names
avoid every builtin, so these imports never make a builtin ambiguous.

`pdf.render(src, page, dpi=)`: a PDF page to an Image through PDFium,
loaded at run time (no native build step); `QU_PDFIUM` or a library file
beside `qu`.

Statistics and models: `normcdf`/`norminv`, `tcdf`/`tinv`/`tpdf`,
`chi2inv`, `fcdf`/`finv`/`fpdf`, `gamcdf`/`gaminv`/`gampdf`,
`betacdf`/`betainv`/`betapdf`, `expcdf`/`expinv`/`exppdf` (MATLAB names
and parameterisations, broadcasting); `lda_model`, `qda_model`,
`pls_model`, `ica_model`/`ica` on the `predict`/`transform` protocol.

`load_library`/`native_call`: call C functions in a `.dll`/`.so`/`.dylib`
with a stated signature (scalars of one type, or double-array kernels);
refused under `--sandbox`.

Output: `qu run` and `qu eval` now stream output as it is printed
(line-flushed on a terminal, buffered into files and pipes) instead of
printing everything when the script ends -- a watcher loop shows each
round, and output before an error is no longer lost; `flush()` and
`sleep`/`read_input` push pending output out; `--report` keeps the old
behaviour and `--live` still forces per-line flushing into pipes.
`replace`/`regex_replace` gain `keep=` (leave matches inside the kept text
alone -- the stand-in for lookahead). `qu eval` joins all its arguments
and strips the single quotes cmd.exe leaves in place.

`regionprops`/`blob_stats`, `image_regions` and `image.regions` now share
one measurement implementation; names and result shapes are unchanged.

**Behaviour changes:** `image_regions(..., unit="px", pixel_size=...)` is
now refused (it labelled scaled numbers as pixels), and `unit="px"`
without `pixel_size=` is accepted. `qu-image` is always linked; the
`image` feature still gates the `image.*` module.

**Known open:** `sleep` takes milliseconds while its documentation says
seconds -- unchanged pending a decision on which is right.

## [0.4.0] - 2026-09-24

ML toolkit: function-level autodiff transforms (`jacobian`, `hessian`,
`value_and_grad`, `vmap`, `check_grads`) on top of the existing
reverse-mode tape; `circuit_fit`/`sysid` wiring the existing EIS circuit
element set into the fit/predict/score protocol, with AIC-based topology
selection over a 7-candidate ladder; four new estimators on the
`ModelHandle` protocol (`isolation_forest`, `gaussian_process`, `nmf`,
`arima`). `hdbscan`/`umap` deliberately deferred -- both are hard to get
right from scratch and a shape-correct-but-subtly-wrong version is worse
than not shipping. A real `nmf.predict` convergence bug (re-encoding a
fitted row returned different coefficients than the fit itself assigned
it) was caught by known-answer tests and fixed to run to convergence.

Shell/process toolkit: `setenv`/`unsetenv`, `env=` on `exec`/`shell`,
`kill(pid)` and `timeout=` on `exec` (both tree-killing via `taskkill
/T` on Windows so a `cmd /C`-wrapped child's own children don't survive
past the deadline), and a VB.NET-`Process`-style async handle
(`process_spawn`/`process_poll`/`process_read`/`process_wait`/
`process_kill`/etc.) for spawning without blocking and polling
incrementally.

Six more toolkit branches landed: PID/sliding-mode/fuzzy-PID
controllers; advanced time-frequency (signal-timefreq-advanced); JPEG/
TIFF image codecs; SVG basic I/O (`save_svg`/`load_svg`,
`svg.rect`/`svg.circle`/`svg.line`/`svg.path`/`svg.text`); a PDF toolkit
(`import pdf` -- `page_count`/`info`/`merge`/`extract_pages`/
`extract_text`, on `lopdf`).

Fixed a pre-existing, previously-unexplained test-infrastructure bug:
several `qu-interp` tests (the NN/autodiff-heavy ones) overflow the
default debug-build stack on Windows and abort the whole test binary,
silently truncating every test scheduled after them. `engine/.cargo/
config.toml` already set `RUST_MIN_STACK` for this, but Cargo only
discovers `.cargo/config.toml` walking up from the working directory,
never down into subdirectories -- invisible to `cargo test --manifest-
path engine/Cargo.toml` run from the repo root. A matching root-level
`.cargo/config.toml` closes that gap.

Auto-laid-out diagram rendering, the box/arrow "smart art" layout layer
noted as missing in BACKLOG.md (2026-09-10): `diagram_pipeline(fn)` draws
a `|>` pipe chain as a left-to-right chain of boxes; `algorigram(name)`
draws a function's control flow (`if`/`else`, loops, `select case`,
`try`/`catch`) as a top-to-bottom flowchart. Both return SVG and accept
`file=` to write `.svg`/`.html` directly (`.png` is refused, same
whole-figure-rasterizer scoping as `savefig`).

The rest of the signal toolkit deferred out of v0.3.0 (§8-§11 of
`docs/design/toolkit-signal.md`), now shipped: UART/SPI/I2C/CAN
decoders (`decode_uart`/`decode_spi`/`decode_i2c`/`decode_can`); a
streaming block/state processor (`block_process`, `blocks`,
`processor`/`process`); WAV file I/O (`codec.write_wav`/`encode_wav`,
joining the existing `codec.decode_wav`); transfer functions and
impedance (`transfer_function`, `impedance(voltage, current, ...)`,
`bode`); calibration, units, markers and metadata
(`calibrate`/`apply_gain`/`apply_offset`/`convert_unit`,
`metadata()`/`set_metadata`, `add_marker`/`add_region`) -- `Value::Signal`
now carries this as a third field, empty and free for every signal that
never sets one; an LMS adaptive FIR filter (`lms_init`); multirate
resampling (`upsample`/`downsample`/`resample_int`), plus a **behavior
change**: `resample_to()` now anti-alias filters before decimating when
lowering the rate, instead of aliasing (it was pure linear interpolation
between grids before); digital-comms coding (`qam_modulate`/
`qam_demodulate`, `hamming74_encode`/`hamming74_decode`, `crc`/
`crc_check`); delay-and-sum beamforming (`beamform`, `steer_delays`).
Also 3 P0 correctness fixes from a defect review: `delay()` no longer
overflows on an extreme shift, `gain()` rejects a NaN `db` instead of
silently producing NaN samples, and `block_process()` tags its output
Signal-vs-Vec by genuine per-block agreement rather than a coincidental
aggregate-length match.

## [0.3.0] - 2026-09-18

Signal toolkit expansion, scoped to what actually shipped (see
`docs/design/toolkit-signal.md`'s "v0.3.0 status" note for the full
shipped-vs-deferred breakdown): diagnostics and integrity checks
(`is_clipped`/`find_clipping`/`detect_saturation`/`verify_signal`),
rolling statistics, pulse/edge metrics, missing-sample and outlier
handling, `wrap()`/`remove_noise()`, and a `mem_usage()` builtin plus a
`profile_start()`/`profile_end()` region profiler for comparing methods
on memory as well as speed. `qu repl <file.qu>` (run a script, keep its
session alive) and a real Jupyter kernel (`qu-jupyter`, notebooks in VS
Code/JupyterLab with persistent state across cells) round out the
run/REPL story. Qu Studio's Run button is now backed by a persistent
kernel session instead of a one-shot subprocess per click. Protocol
decoders, audio file I/O, calibration, and transfer-function/impedance
measurement (§8/§9/§10/§11 of the signal-toolkit spec) remain unstarted
and are deferred to the next version.

## [0.2.4] - 2026-09-18

Dependabot security fixes (26 of 32 alerts, all criticals), the
linux-x86_64-static (musl) release build fixed for real (vendored
OpenSSL, then a second musl-only C++ toolchain gap in `tokenizers`),
Node.js 20->22 in CI (20 is past end-of-life), a Windows-runner npm
install fix, and the macos-x86_64 leg dropped from the release matrix
(the hosted runner never got scheduled, not a build problem). Also
covers everything that had accumulated under `[Unreleased]` through
v0.2.2/v0.2.3, retitled here since those tags shipped without a
changelog update.

### Breaking

- **Assignment inside a function now binds locally.** It used to bind to
  the module-level variable of that name whenever one existed, so a helper
  using ordinary names for its own bookkeeping silently overwrote the
  caller's. Reads still fall through to the enclosing scope; write
  `global name` to write through. Measured across 157 scripts: one needed
  a one-line change.

### Added

- `global a, b` — declares that a function writes to module scope.

- **Complex matrix linear algebra**: `det`, `norm`, `cond`, `rank`,
  `svd`, `lu`, `qr`, `chol`, `eig`, `pinv`, `solve` on complex matrices,
  plus complex index-assignment and complex `hstack`/`vstack`. `eig` is
  Hermitian-only and says so.
- **Complex elementary functions**: `exp`, `log` and `sqrt` gained complex
  branches. `exp(1i * pi)` previously did not evaluate at all.
- **Compressed sensing**, in full: `cs_recover(A, y, method=)` with six
  reconstruction methods — OMP, CoSaMP, subspace pursuit and NIHT (greedy),
  FISTA/ISTA and basis pursuit by ADMM (convex) — plus `coherence`,
  `cs_guarantee` and `tv_denoise`. `debias=true` re-fits the found support
  by least squares, which removes the shrinkage the l1 penalty leaves
  behind. A chapter covering the theory and a catalogue program running all
  six on the same data.
- **`and` and `or` now short-circuit.** The right side is not evaluated
  when the left already decides the answer — which is the meaning of the
  words, and without it the guard idiom every language shares
  (`if i < len(xs) and xs[i] > 0`) errors on exactly the input it exists to
  protect against.
- **`adc(x, bits=, vmin=, vmax=, dither=)`** — quantisation the way an
  instrument does it: a reference range and a resolution, with clipping,
  the LSB, and the `6.02·bits + 1.76` dB ideal to measure against.
- **A noise module**, 1-D and 2-D, in both directions. Noise is specified
  in decibels — `add_noise(x, "gaussian", snr = 3)` — because an amplitude
  is not a statement about a measurement and an SNR is. Nine kinds
  (gaussian, uniform, pink, brown, blue, shot, salt-and-pepper, impulse,
  quantisation), all honouring that number. `hum` with odd harmonics, `emf`
  as carrier plus switching bursts, `distort` in five flavours. Out again:
  `medfilt`/`medfilt2`, `smooth`, `savgol`, `hampel`, `detrend`, and
  `measure_snr` to close the loop.
- **Shapes**: `circle`, `ellipse`, `arc`, `polygon`, `rect`, and `axis off`.
  Drawn in data coordinates, so a circle is the correct ellipse when the
  axis scales differ.
- **Layers**: `capture(fn)` keeps what a function drew, as a value;
  `stamp(layer, x, y, scale=, rotate=)` places a transformed copy. Describe
  a symbol once, place it forty times.
- **Animation**: `animate(fn, frames, path, fps=)` writes one animated SVG,
  no JavaScript. `qu_starry_night.qu` and `qu_sea_waves.qu`.
- **Interactive export**: `explore(fn, path, names=, from=, to=, steps=)`
  writes a self-contained HTML page with a slider per parameter.
- **Colour spaces**: `hsv`, `hsl`, `lab`, `cmyk`, their `to_*` inverses,
  `delta_e` (how different two colours *look*) and `palette(n)`.
- **`load_image` reads PNG**, not only BMP, with the format sniffed from
  the file's bytes. Written on `inflate.rs`'s existing DEFLATE decoder.
- `filter_ba(b, a, x)` / `lfilter` — apply a transfer function from raw
  coefficients, for one you derived yourself or ported from MATLAB or
  scipy.
- **Colours by name.** All 148 CSS names, `#rgb`/`#rrggbb`/`#rrggbbaa`, and
  `rgb(r, g, b)` / `rgba(r, g, b, a)`.
- **Regular expressions**: `regex_match`, `regex_find`, `regex_find_all`,
  `regex_groups`, `regex_replace`, `regex_split`, `regex_count`, and `like`
  for BASIC wildcards.
- **The rest of the string surface**: `after`/`before` (and `_last`),
  `head`/`tail` beyond tables, `grep`, `parse_as`/`scan`, `format`,
  `as_text`, `flip`, `insert`, `remove`, `count`, `last_index_of`,
  `pad_left`/`pad_right`, `capitalize`, `proper`, `lines`, `chars`,
  `compare`, `write_text`/`append_text`, `"ab" * 3`, and the
  `ucase`/`lcase`/`toupper`/`tolower` aliases.
- **`md2html` / `html2md`**, both directions.

- `round(x, digits)`, `log(x, base)`, `replace(s, old, new, count)`,
  `split(s, d, limit)`, `trim(s, chars)`, `sort` on a list of strings.
- `nnls(A, b)` — non-negative least squares (Lawson–Hanson).

- `least_squares(f, x0, lower=, upper=)` — nonlinear least squares on a
  residual function, with box bounds enforced at evaluation time.
- `solve`, `cond`, `trace`, `diag`, `complex(re, im)`.

- **Binary readers**: `read_array`, `read_values`, `read_struct`,
  `read_structs`, `file_size` — enough to read instrument captures
  directly.
- `dash=` / `dot=` on any series-drawing call, matching `vline`/`hline`.

- `alpha=` and `label=` on `fill_between`; `alpha=` on `xspan`/`yspan`;
  `alpha=` on `hist`; `marker=` and `label=` on `errorbar`; `dash=` and
  `width=` on `contour`.
- Twin axes gained independent limits and scales: `ylim`/`yscale` after
  `yyaxis right` now apply to the right side.
- Argument lists may span multiple lines.

- `llms.txt` and an agent guide for coding assistants.

### Changed

- **Keyword arguments a builtin does not read are now an error.** Tracked
  from the code itself rather than a table, so it cannot drift. Found five
  silently-ignored keywords across the repository the day it was switched
  on.
- **Positional arguments past the last one a builtin reads are now an
  error** too. `sqrt(4, 9)` returned 2; `upper("a", "b", "c")` returned
  "A"; `split(s, ",", 2)` and `trim(s, "x")` looked like they took the
  argument they were given and did not. Same read-tracking mechanism as the
  keywords, and variadic builtins exempt themselves: `print` and `plot`
  cannot work without counting or walking their arguments, and both mark
  the whole list read.
- **Maths variables in figure labels are italic**, following TeX: a Latin
  letter standing for a quantity is italic, digits and operators and
  anything inside `\mathrm` are upright.
- `zeros(r, c)` and `ones(r, c)` honour an explicit shape containing a 1.
  `zeros(n, 1)` is a column and `zeros(1, n)` is a row; they used to be
  the same vector. `zeros(size(x))` is unchanged.

### Fixed

- **A named colour was blue on screen and black in the paper.** Colour
  strings reached the renderers untouched, and the renderers disagree: an
  SVG viewer resolves `royalblue`, while `hex_to_rgb` reads `"ro"` as hex,
  fails, and falls back to zero. Nothing was printed either time.
  `color = "notacolour"` behaved identically and was never refused. Every
  colour now resolves to `#rrggbb` where the argument is read, and one that
  does not resolve is an error naming the nearest real colour.
- **PDF: undeclared math font.** A figure labelled only with lower-case
  Greek referenced a font the page never declared — Latin Modern Roman has
  no lower-case Greek, so no text face was emitted and the math face
  inherited the wrong slot. Every Greek letter vanished.
- **Legends were sized from LaTeX source, not drawn text.** A 56-character
  source that draws as 21 characters produced a box three times too wide,
  wide enough that the layout gave up and moved the legend outside,
  costing half the plot. Every legend containing maths was affected.
- **Dotted rules were invisible.** A dash was a fixed pattern at any
  width while a dot scaled with the line width, so a thin dotted rule
  dotted itself out of existence.
- **Callout text lay across its own arrow.** The label is now placed
  opposite the arrow's direction of travel.
- **A legend's plain-circle swatch ignored `fill=`**, so filled markers
  were keyed with an outline. Every other glyph already honoured it.
- **`stft` reported the wrong quantity** when the window exceeded the
  signal: "fft requires at least 1 sample; received 8". It now names the
  window and the signal length.
- `inv` rejected complex matrices although the implementation existed and
  `M ^ -1` already reached it.
- `\sqrt{...}` and accented groups lost the styling of their contents, so
  `\widehat{\mathrm{CF}}` set italic and `\sqrt{2\ln K}` italicised "ln".

### Documentation

- **[Start Here](book/src/getting-started/start-here.md)** — a tutorial
  that assumes no programming at all.
- **[From Zero](book/src/getting-started/from-zero.md)** — a complete
  first session that runs as written, no external data.
- **Builtin index** generated from the interpreter's own name table, so it
  cannot claim a function the engine lacks. Coverage of the 683 builtins
  went from 87% to 100%.
- `tools/check_docs.sh` runs every ```qu block in the documentation and
  reports how far into each document a reader gets before it breaks. It
  found the `stft` and `complex` defects above.
- README, LICENSE (CC BY-NC-SA 4.0) and NOTICE, none of which existed.

### Verification

Ports checked against their reference implementations, on the same
inputs:

| Port | Result |
|---|---|
| Per-tone EIS extraction | six reported figures reproduce the Python exactly |
| Kramers-Kronig fit with automatic parameters | every reported number exact; 0.014 s against numpy's 0.060 s |
| Known-support recovery | the reference's operational facts reproduced |
| Half-rule conditioning | exact |
| `nnls`, `least_squares` | match SciPy to the digit |
| Complex linear algebra | matches NumPy; `L·U` and `Q·R` reproduce to 1e-12 |
