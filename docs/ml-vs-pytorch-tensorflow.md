# Qu machine learning vs scikit-learn, PyTorch and TensorFlow

Snapshot 2026-12-05, master `d1dbd03b3`. **How each claim was checked:** "present"
means the name is in `builtins()` of the built engine (1399 names). It does *not*
mean the function was exercised or matches the other framework's numbers; only
rows marked **run** were run. "absent" means the name is not in `builtins()`
(a library function may still be composable from other builtins, see Notes).
Reference versions on the test box: torch 2.12 (CPU timings), TensorFlow/Keras 2.21,
scikit-learn 1.8.

## Tier 1: shallow / classical ML (scikit-learn territory)

| Capability | Qu | Note |
|---|---|---|
| Linear / ridge / lasso / elastic net / OLS | present: `ols_model`, `ridge_model`, `lasso_model`, `elastic_net_model` | `*_model` objects with fit/predict |
| Logistic regression, naive Bayes, SVM, kNN | present: `logistic_model`, `naive_bayes_model`, `svm_model`, `knn_model` | |
| Trees, random forest, gradient boosting, isolation forest | present: `tree_model`, `random_forest_model`, `gradient_boosting_model`, `isolation_forest` | no XGBoost/LightGBM-style GPU boosting |
| Clustering | present: `kmeans_model`, `gmm_model`, `dbscan`, `agglomerative` | absent: spectral clustering, OPTICS |
| Dimensionality reduction | present: `pca_model`, `tsne` | absent: UMAP |
| Gaussian processes | present: `gaussian_process` | |
| Model selection / metrics | present: `cross_val`, `train_test_split`, `stratified_split`, `train_val_test_split`, `confusion_matrix`, `roc_auc`, `roc_curve`, `classification_report`, `precision`, `recall`, `f1`, `log_loss` | absent: grid/random search, pipelines |

Verdict: breadth is close to scikit-learn's core. Depth (solver options,
sparse input, sample weights, calibration) was not audited.

## Tier 2: feed-forward deep learning

| Capability | Qu | PyTorch / Keras |
|---|---|---|
| Layers | `dense_layer`, `dropout_layer`, `sequential`, `mlp_classifier`, `quick_mlp` | far larger layer zoo |
| Activations | in `dense_layer`: `relu`, `leaky_relu`, `gelu`, `silu`, `tanh`, `sigmoid` (v0.4.28); `softmax` as a function | absent: ELU, softplus, GLU variants |
| Losses | `"mse"`, `"cross_entropy"` (index labels or one-hot, since v0.4.25), `"huber"`, `"bce"` (v0.4.28) | absent: NLL, cosine, focal, hinge |
| Optimizers | `sgd`, `adam`, `adamw`, `adamax`, `nadam`, `rmsprop`, `adagrad`, `adadelta`, `nesterov_sgd` | comparable set |
| LR control | `lr_plateau`, `lr_adaptive` | absent: cosine/step/warmup schedules |
| Autodiff | `grad`, `value_and_grad`, `jacobian`, `hessian`, `param`, `stop_grad`, `check_grads` | comparable core; Qu also has `hessian` built in |
| Training loop extras | `train_loop`; `.fit(batch_size=, shuffle=, clip_grad=)` (v0.4.28) | absent: early stopping, data loader objects, mixed precision |

Verdict: the fundamentals work; minibatching and clipping landed in v0.4.28.
Schedules and early stopping are the remaining ergonomic gaps.

## Tier 3: convolutional and recurrent

| Capability | Qu (v0.4.28) | Note |
|---|---|---|
| Conv / pooling | `conv_layer`, `separable_conv_layer`, `maxpool_layer`, `avgpool_layer`, `global_avg_pool_layer` in `sequential(..., input=)` | no dilation, groups or transposed conv layers |
| Normalisation | `batchnorm_layer`, `layernorm_layer` | no group norm |
| Residual / classic nets | `residual_layer`; `vgg_net`, `resnet`, `xception_net` | small CIFAR-scale versions, no pretrained weights |
| Recurrent | `rnn_layer`, `gru_layer`, `lstm_layer` (last state or all states) | no bidirectional or packed sequences |

## Tier 4: attention and transformers

| Capability | Qu (v0.4.28) | PyTorch / TF |
|---|---|---|
| Embedding, positional encoding | `embedding_layer`, `positional_layer` (sinusoidal) | plus learned, RoPE |
| Transformer block | `transformer_layer(heads=, ff=, causal=)`, trainable | `nn.TransformerEncoderLayer` / Keras equivalent |
| Sequence classification | works (see the zoo example) | standard |
| Language modelling | not yet: `dense_layer` flattens the sequence, there is no per-token output head | standard |
| Pretrained models | `llm_load` present (not exercised here) | Hugging Face ecosystem |

Everything in tiers 3 and 4 is CPU only. Gradients are checked against finite
differences; forward outputs have not been compared number for number with
PyTorch.

## Infrastructure

| | Qu | PyTorch / TF |
|---|---|---|
| GPU | `gpu_matmul`, `device_used`, `gpu_probe_info` (matmul only) | full tensor/autograd on CUDA |
| Model I/O | `save_model`, `load_model` | plus ONNX/SavedModel/TorchScript export (absent in Qu) |
| Interop | `backend="pytorch"` per-call fit (dense+relu only, mse/cross_entropy, sgd/adam), optional libtorch engine | n/a |

## Measured: small MLP training speed (**run**)

2000 x 20 random features, XOR-like binary target, layers 20-64-64-2, full-batch
Adam lr 0.01, 100 epochs, cross-entropy, CPU only, shared machine so +-30% noise.

| Framework | seconds (3 runs) | final loss |
|---|---|---|
| Qu 0.4.x release | 1.02, 0.99, 0.96 | 0.0013 |
| PyTorch 2.12 CPU | 1.91, 1.31, 0.91 | 0.00015 |
| Keras 2.21 CPU (`fit`, batch 2000) | 4.9, 5.0, 5.9 | 0.0003-0.0007 |

At this size Qu is on par with PyTorch and ahead of Keras (whose per-`fit`
overhead dominates). This says nothing about large models, GPU training or
minibatch workloads, where PyTorch/TF's kernels and CUDA backend win by orders
of magnitude. Final losses differ because the initialisations differ; this is
a speed comparison, not an accuracy one.

## What to build next, in order of payoff

1. ~~Minibatching, gradient clipping~~ and ~~`gelu`/`leaky_relu`, Huber/BCE~~ (done, v0.4.28). Early stopping and cosine/warmup LR schedules next.
2. NLL/hinge losses, ELU/softplus.
3. A per-token output head, so a small GPT-style model can train.
4. Early stopping, validation data and saving these models without HDF5.
5. Faster kernels and GPU training for the native layers.
